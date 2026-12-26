//! F8.2: binário/main `spectacle` ligando `spectacle_app::AppActor` e
//! `spectacle_ipc::EventQueue` ao `SpectacleCore`/QML (via `spectacle-qt`).
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::time::{Duration, Instant};

use spectacle_app::{AppActor, AppCommand};
use spectacle_capture::orchestration::{GrabModeSet, resolve_grab_mode};
use spectacle_cli::{ParsedAction, StartMode, parse_argv};
use spectacle_config::Settings;
use spectacle_domain::GrabMode;
use spectacle_domain::RecordingMode;
use spectacle_ipc::{EventQueue, ServiceHandle, ServiceNames, UniqueOutcome, start_unique_service};
use spectacle_qt::capture_flow;

#[derive(Default)]
struct MainStats {
    commands: u32,
    events: u32,
}

fn start_mode_i32(mode: StartMode) -> i32 {
    match mode {
        StartMode::Gui => 0,
        StartMode::Background => 1,
        StartMode::Dbus => 2,
    }
}

fn perform_capture(
    grab_bits: i32,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
    start_mode: StartMode,
    output: Option<String>,
    service: Option<&ServiceHandle>,
) {
    match capture_flow::capture(
        grab_bits,
        include_pointer,
        include_decorations,
        include_shadow,
    ) {
        Ok(frame) => {
            let show_viewer = matches!(start_mode, StartMode::Gui);
            let output_url = output.clone().unwrap_or_default();
            let ok = spectacle_qt::main_runtime::present_capture(
                &frame.rgba,
                frame.width,
                frame.height,
                frame.scale,
                &frame.title,
                show_viewer,
                &output_url,
                start_mode_i32(start_mode),
            );
            if let (Some(handle), Some(path)) = (service, output.as_deref()) {
                let _ = handle.emit_screenshot_taken(path);
            }
            eprintln!(
                "SPECTACLE_MAIN_CAPTURE_RESULT backend={} ok={} width={} height={} viewer={} output={}",
                frame.backend, ok, frame.width, frame.height, show_viewer, output_url
            );
        }
        Err(error) => {
            eprintln!("SPECTACLE_MAIN_CAPTURE_ERROR {error}");
            spectacle_qt::main_runtime::show_error_message(&error, start_mode_i32(start_mode));
            if let Some(handle) = service.filter(|_| matches!(start_mode, StartMode::Dbus)) {
                let _ = handle.emit_screenshot_failed(&error);
            }
        }
    }
}

fn execute_commands(
    commands: Vec<AppCommand>,
    stats: &mut MainStats,
    service: Option<&ServiceHandle>,
) -> Option<i32> {
    for command in commands {
        stats.commands += 1;
        match command {
            AppCommand::OpenDialog { start_mode } => {
                eprintln!("SPECTACLE_MAIN_CMD open_dialog start_mode={start_mode:?}");
                spectacle_qt::main_runtime::show_dialog();
            }
            AppCommand::EditExisting { path, start_mode } => {
                eprintln!("SPECTACLE_MAIN_CMD edit_existing start_mode={start_mode:?} path={path}");
                if !spectacle_qt::main_runtime::edit_existing(&path) {
                    eprintln!("spectacle: failed to open existing image {path}");
                }
            }
            AppCommand::Capture {
                grab_mode,
                delay_ms,
                include_pointer,
                include_decorations,
                include_shadow,
                start_mode,
                output,
                ..
            } => {
                eprintln!(
                    "SPECTACLE_MAIN_CMD capture grab_mode={grab_mode:?} delay_ms={delay_ms} start_mode={start_mode:?}"
                );
                spectacle_qt::main_runtime::capture(
                    grab_mode as u8 as i32,
                    delay_ms,
                    include_pointer,
                    include_decorations,
                    include_shadow,
                    start_mode_i32(start_mode),
                );
                perform_capture(
                    grab_mode as u8 as i32,
                    include_pointer,
                    include_decorations,
                    include_shadow,
                    start_mode,
                    output.clone(),
                    service,
                );
            }
            AppCommand::StartRecording {
                mode,
                include_pointer,
                output,
            } => {
                eprintln!(
                    "SPECTACLE_MAIN_CMD start_recording mode={mode:?} pointer={include_pointer} output={output:?}"
                );
                spectacle_qt::main_runtime::start_recording(mode as u8 as i32, include_pointer);
            }
            AppCommand::FinishRecording => {
                eprintln!("SPECTACLE_MAIN_CMD finish_recording");
                spectacle_qt::main_runtime::finish_recording();
            }
            AppCommand::OpenUris { uris } => {
                eprintln!("SPECTACLE_MAIN_CMD open_uris uris={uris:?}");
            }
            AppCommand::PrintAndQuit { text } => {
                print!("{text}");
                return Some(0);
            }
            AppCommand::Quit => {
                return Some(0);
            }
        }
    }
    None
}

fn recording_name(mode: Option<RecordingMode>) -> &'static str {
    match mode {
        Some(RecordingMode::Screen) => "screen",
        Some(RecordingMode::Window) => "window",
        Some(RecordingMode::Region) => "region",
        None => "none",
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let bin = args.first().map(String::as_str).unwrap_or("spectacle");
    let working_dir = std::env::current_dir()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    let invocation = match parse_argv(&args) {
        Ok(invocation) => invocation,
        Err(error) => {
            eprint!("{}", error.message(bin));
            return ExitCode::from(1);
        }
    };
    let cli = match invocation.action {
        ParsedAction::Help => {
            print!("{}", spectacle_cli::render_help(&invocation.bin));
            return ExitCode::SUCCESS;
        }
        ParsedAction::HelpAll => {
            print!("{}", spectacle_cli::render_help_all(&invocation.bin));
            return ExitCode::SUCCESS;
        }
        ParsedAction::Version => {
            print!("{}", spectacle_cli::version_text());
            return ExitCode::SUCCESS;
        }
        ParsedAction::Author => {
            print!("{}", spectacle_cli::author_text());
            return ExitCode::SUCCESS;
        }
        ParsedAction::License => {
            print!("{}", spectacle_cli::license_text());
            return ExitCode::SUCCESS;
        }
        ParsedAction::Run(cli) => cli,
    };

    // QApplication/QML (CXX-Qt) antes de qualquer janela.
    let _app = spectacle_qt::overlay::create_application();
    if let Some(desktop_file) = cli.desktop_file.as_deref() {
        spectacle_qt::main_runtime::set_desktop_file(desktop_file);
    }
    spectacle_qt::init_qml_module();

    // Instância única / D-Bus (`--new-instance` não registra no barramento).
    let names = ServiceNames::default();
    let mut service: Option<ServiceHandle> = None;
    let mut is_primary = false;
    match start_unique_service(&names, cli.new_instance, &args, &working_dir) {
        Ok(UniqueOutcome::Primary(handle)) => {
            eprintln!(
                "SPECTACLE_MAIN_READY primary=true unique={} public={}",
                handle.names().unique,
                handle.names().public
            );
            let _ = spectacle_ipc::emit_unity_launcher_update(
                handle.connection(),
                "org.kde.spectacle",
                &spectacle_ipc::reset_properties(),
            );
            if std::env::var_os("SPECTACLE_MAIN_NO_KGLOBALACCEL").is_none() {
                match spectacle_ipc::KGlobalAccelClient::connect() {
                    Ok(client) => match client.register_defaults() {
                        Ok(registered) => {
                            eprintln!(
                                "SPECTACLE_MAIN_KGLOBALACCEL registered={}",
                                registered.len()
                            );
                            if let Ok(iter) = client.pressed_iterator() {
                                let queue = handle.events().clone();
                                std::thread::spawn(move || {
                                    for message in iter {
                                        if let Ok(pressed) =
                                            spectacle_ipc::parse_pressed_signal(&message)
                                        {
                                            queue.push(spectacle_ipc::IpcEvent::Action(
                                                spectacle_ipc::ActionRequest {
                                                    action_name: pressed.action_id,
                                                    parameter: Vec::new(),
                                                    platform_data: Default::default(),
                                                },
                                            ));
                                        }
                                    }
                                });
                            }
                        }
                        Err(error) => eprintln!("SPECTACLE_MAIN_KGLOBALACCEL unavailable={error}"),
                    },
                    Err(error) => eprintln!("SPECTACLE_MAIN_KGLOBALACCEL unavailable={error}"),
                }
            }
            service = Some(handle);
            is_primary = true;
        }
        Ok(UniqueOutcome::Forwarded { exit_status }) => {
            return ExitCode::from(exit_status.clamp(0, 255) as u8);
        }
        Ok(UniqueOutcome::Independent) => {
            eprintln!("SPECTACLE_MAIN_READY primary=false new_instance=true");
        }
        Err(error) => {
            eprintln!("spectacle: D-Bus service unavailable: {error}");
            eprintln!("SPECTACLE_MAIN_READY primary=false no_dbus=true");
        }
    }

    let settings: Settings = spectacle_qt::config::load_settings();
    if std::env::var_os("SPECTACLE_RECORD_FAKE").is_some() {
        spectacle_qt::main_runtime::set_fake_recording(true);
    }
    let mut actor = AppActor::with_common_capabilities();
    let mut stats = MainStats::default();

    // Ativação inicial (CLI/flags) via AppActor.
    let initial = match actor.handle_activation_args(&args, &working_dir, &settings) {
        Ok(commands) => commands,
        Err(error) => {
            eprintln!("spectacle: {error}");
            return ExitCode::from(1);
        }
    };
    let background_capture = initial.iter().any(|command| {
        matches!(
            command,
            AppCommand::Capture {
                start_mode: StartMode::Background | StartMode::Dbus,
                ..
            }
        )
    });
    if let Some(code) = execute_commands(initial, &mut stats, service.as_ref()) {
        return ExitCode::from(code as u8);
    }
    if background_capture {
        for _ in 0..8 {
            spectacle_qt::main_runtime::process_events(10);
        }
        eprintln!(
            "SPECTACLE_MAIN_PROBE result=background commands={} windows={} dialogs={}",
            stats.commands,
            spectacle_qt::main_runtime::window_count(),
            spectacle_qt::main_runtime::dialog_visible()
        );
        return ExitCode::SUCCESS;
    }

    let probe_timeout = std::env::var("SPECTACLE_MAIN_PROBE_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    let started = Instant::now();
    let mut had_window = spectacle_qt::main_runtime::window_count() > 0;

    loop {
        if let Some(handle) = service.as_ref() {
            let queue: &EventQueue = handle.events();
            let pending = queue.len() as u32;
            if pending > 0 {
                stats.events += pending;
                let commands = actor.drain_queue(queue, &settings);
                if let Some(code) = execute_commands(commands, &mut stats, service.as_ref()) {
                    return ExitCode::from(code as u8);
                }
            }
        }
        spectacle_qt::main_runtime::process_events(10);
        while let Some(mode) = capture_flow::take_pending_capture() {
            let capture_mode = spectacle_qt::config::capture_mode_from_i32(mode)
                .unwrap_or(spectacle_config::CaptureMode::AllScreens);
            let grab = resolve_grab_mode(capture_mode, GrabModeSet::xcb(2))
                .unwrap_or(GrabMode::AllScreens);
            let settings = spectacle_qt::config::load_settings();
            eprintln!("SPECTACLE_MAIN_CMD capture_from_qml mode={mode} grab={grab:?}");
            stats.commands += 1;
            perform_capture(
                grab as u8 as i32,
                settings.gui.include_pointer,
                settings.gui.include_decorations,
                settings.gui.include_shadow,
                StartMode::Gui,
                None,
                service.as_ref(),
            );
        }
        let windows = spectacle_qt::main_runtime::window_count();
        if windows > 0 {
            had_window = true;
        }
        let timed_out =
            probe_timeout.is_some_and(|ms| started.elapsed() >= Duration::from_millis(ms));
        if timed_out {
            eprintln!(
                "SPECTACLE_MAIN_PROBE result=timeout commands={} events={} dialogs={} windows={} primary={} recording={}",
                stats.commands,
                stats.events,
                spectacle_qt::main_runtime::dialog_visible(),
                windows,
                is_primary,
                recording_name(actor.recording_mode()),
            );
            return ExitCode::SUCCESS;
        }
        if had_window && windows == 0 {
            return ExitCode::SUCCESS;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
