//! F8.2: binário/main `spectacle` ligando `spectacle_app::AppActor` e
//! `spectacle_ipc::EventQueue` ao `SpectacleCore`/QML (via `spectacle-qt`).
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::time::{Duration, Instant};

use spectacle_app::{AppActor, AppCommand, LauncherUpdate};
use spectacle_capture::CaptureError;
use spectacle_capture::orchestration::resolve_grab_mode;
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

struct PendingCapture {
    grab_bits: i32,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
    start_mode: StartMode,
    output: Option<String>,
    started: Instant,
    last_tick: Instant,
    delay_ms: i64,
    windows_hidden: bool,
}

fn emit_launcher_update(update: &LauncherUpdate, service: Option<&ServiceHandle>) {
    let (kind, value, properties) = match update {
        LauncherUpdate::Reset => ("reset", String::new(), spectacle_ipc::reset_properties()),
        LauncherUpdate::Started => (
            "started",
            String::new(),
            spectacle_ipc::started_properties(),
        ),
        LauncherUpdate::Progress(progress) => (
            "progress",
            format!("{progress:.4}"),
            spectacle_ipc::progress_properties(*progress),
        ),
        LauncherUpdate::Stopped => (
            "stopped",
            String::new(),
            spectacle_ipc::stopped_properties(),
        ),
    };
    eprintln!("SPECTACLE_LAUNCHER_UPDATE kind={kind} value={value}");
    if let Some(handle) = service {
        let _ = spectacle_ipc::emit_unity_launcher_update(
            handle.connection(),
            "org.kde.spectacle",
            &properties,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn schedule_or_run_capture(
    actor: &mut AppActor,
    pending_capture: &mut Option<PendingCapture>,
    grab_bits: i32,
    delay_ms: i64,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
    start_mode: StartMode,
    output: Option<String>,
    service: Option<&ServiceHandle>,
) -> bool {
    let delay_ms = capture_flow::effective_capture_delay(delay_ms);
    if pending_capture.take().is_some() {
        if let Some(update) = actor.cancel_launcher_delay() {
            emit_launcher_update(&update, service);
        }
        spectacle_qt::main_runtime::capture_delay_restore();
    }
    if delay_ms > 0 {
        eprintln!("SPECTACLE_MAIN_DELAY start ms={delay_ms}");
        let minimized = spectacle_qt::main_runtime::capture_delay_begin();
        eprintln!("SPECTACLE_MAIN_DELAY windows_minimized={minimized}");
        for update in actor.begin_launcher_delay(delay_ms) {
            emit_launcher_update(&update, service);
        }
        spectacle_qt::main_runtime::set_capture_delay(delay_ms as i32, 0.0);
        *pending_capture = Some(PendingCapture {
            grab_bits,
            include_pointer,
            include_decorations,
            include_shadow,
            start_mode,
            output,
            started: Instant::now(),
            last_tick: Instant::now(),
            delay_ms,
            windows_hidden: false,
        });
        false
    } else {
        perform_capture(
            grab_bits,
            include_pointer,
            include_decorations,
            include_shadow,
            start_mode,
            output,
            service,
        )
    }
}

fn advance_pending_capture(
    actor: &mut AppActor,
    pending_capture: &mut Option<PendingCapture>,
    service: Option<&ServiceHandle>,
) -> bool {
    if capture_flow::take_cancel_request() {
        if let Some(canceled) = pending_capture.take() {
            if let Some(update) = actor.cancel_launcher_delay() {
                emit_launcher_update(&update, service);
            }
            spectacle_qt::main_runtime::set_capture_delay(0, 0.0);
            spectacle_qt::main_runtime::capture_delay_restore();
            eprintln!("SPECTACLE_MAIN_DELAY canceled ms={}", canceled.delay_ms);
            eprintln!("SPECTACLE_MAIN_DELAY restore_windows=1");
            let has_viewer = spectacle_qt::main_runtime::has_viewer_window();
            let (action, exit_now) = match canceled.start_mode {
                StartMode::Background => ("background", false),
                StartMode::Dbus => ("quit", true),
                StartMode::Gui => {
                    if has_viewer {
                        ("viewer", false)
                    } else {
                        ("quit", true)
                    }
                }
            };
            eprintln!(
                "SPECTACLE_MAIN_CANCELED start_mode={:?} action={} viewer={}",
                canceled.start_mode, action, has_viewer
            );
            return exit_now;
        }
        return false;
    }
    let Some((started, delay_ms, last_tick, windows_hidden)) =
        pending_capture.as_ref().map(|pending| {
            (
                pending.started,
                pending.delay_ms,
                pending.last_tick,
                pending.windows_hidden,
            )
        })
    else {
        return false;
    };
    let now = Instant::now();
    let elapsed_ms = started.elapsed().as_millis() as i64;
    if elapsed_ms < delay_ms && now.duration_since(last_tick) < Duration::from_millis(16) {
        return false;
    }
    if let Some(pending) = pending_capture.as_mut() {
        pending.last_tick = now;
    }
    let tick = actor.advance_launcher_delay(elapsed_ms);
    let remaining_ms = (delay_ms - elapsed_ms).max(0) as i32;
    let progress = if delay_ms > 0 {
        (elapsed_ms as f64 / delay_ms as f64).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if remaining_ms > 0 && remaining_ms <= 500 && !windows_hidden {
        spectacle_qt::main_runtime::capture_delay_hide();
        if let Some(pending) = pending_capture.as_mut() {
            pending.windows_hidden = true;
        }
        eprintln!("SPECTACLE_MAIN_DELAY hide_windows=1 remaining_ms={remaining_ms}");
    }
    if !tick.finished {
        spectacle_qt::main_runtime::set_capture_delay(remaining_ms, progress);
    }
    for update in &tick.updates {
        emit_launcher_update(update, service);
    }
    if tick.finished
        && let Some(done) = pending_capture.take()
    {
        spectacle_qt::main_runtime::set_capture_delay(0, 0.0);
        eprintln!("SPECTACLE_MAIN_DELAY done ms={}", done.delay_ms);
        return perform_capture(
            done.grab_bits,
            done.include_pointer,
            done.include_decorations,
            done.include_shadow,
            done.start_mode,
            done.output,
            service,
        );
    }
    false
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
) -> bool {
    match capture_flow::capture(
        grab_bits,
        include_pointer,
        include_decorations,
        include_shadow,
    ) {
        Ok(frame) => {
            let show_viewer = matches!(start_mode, StartMode::Gui);
            let output_url = output.clone().unwrap_or_default();
            let sub_geometries = frame.sub_geometries_string();
            let screen = frame.screen.as_deref().unwrap_or("");
            if grab_bits == 64 && show_viewer {
                let ok = spectacle_qt::main_runtime::show_region_overlay(
                    &frame.rgba,
                    frame.width,
                    frame.height,
                    frame.scale,
                    frame.logical_x,
                    frame.logical_y,
                    &sub_geometries,
                    &frame.title,
                );
                eprintln!(
                    "SPECTACLE_MAIN_CAPTURE_RESULT backend={} ok={} width={} height={} scale={} logical={},{} screen={} region_overlay=true output={}",
                    frame.backend,
                    ok,
                    frame.width,
                    frame.height,
                    frame.scale,
                    frame.logical_x,
                    frame.logical_y,
                    screen,
                    output_url
                );
            } else {
                let ok = spectacle_qt::main_runtime::present_capture(
                    &frame.rgba,
                    frame.width,
                    frame.height,
                    frame.scale,
                    frame.logical_x,
                    frame.logical_y,
                    &sub_geometries,
                    screen,
                    &frame.title,
                    show_viewer,
                    &output_url,
                    start_mode_i32(start_mode),
                );
                if let (Some(handle), Some(path)) = (service, output.as_deref()) {
                    let _ = handle.emit_screenshot_taken(path);
                }
                eprintln!(
                    "SPECTACLE_MAIN_CAPTURE_RESULT backend={} ok={} width={} height={} scale={} logical={},{} sub_geometries={} screen={} viewer={} output={}",
                    frame.backend,
                    ok,
                    frame.width,
                    frame.height,
                    frame.scale,
                    frame.logical_x,
                    frame.logical_y,
                    sub_geometries,
                    screen,
                    show_viewer,
                    output_url
                );
            }
            false
        }
        Err(CaptureError::Cancelled) => {
            eprintln!("SPECTACLE_MAIN_CAPTURE_CANCELED start_mode={start_mode:?}");
            match start_mode {
                StartMode::Gui => {
                    let has_viewer = spectacle_qt::main_runtime::has_viewer_window();
                    eprintln!("SPECTACLE_MAIN_CAPTURE_CANCELED_ACTION viewer={has_viewer}");
                    !has_viewer
                }
                StartMode::Background | StartMode::Dbus => true,
            }
        }
        Err(error) => {
            let error = error.to_string();
            eprintln!("SPECTACLE_MAIN_CAPTURE_ERROR {error}");
            if matches!(start_mode, StartMode::Gui) {
                spectacle_qt::main_runtime::capture_delay_restore();
            }
            spectacle_qt::main_runtime::show_error_message(&error, start_mode_i32(start_mode));
            if let Some(handle) = service.filter(|_| matches!(start_mode, StartMode::Dbus)) {
                let _ = handle.emit_screenshot_failed(&error);
            }
            false
        }
    }
}

fn execute_commands(
    commands: Vec<AppCommand>,
    stats: &mut MainStats,
    actor: &mut AppActor,
    pending_capture: &mut Option<PendingCapture>,
    service: Option<&ServiceHandle>,
) -> Option<i32> {
    if spectacle_qt::main_runtime::capture_activation_token() {
        eprintln!("SPECTACLE_MAIN_ACTIVATION_TOKEN captured=1");
    }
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
                if schedule_or_run_capture(
                    actor,
                    pending_capture,
                    grab_mode as u8 as i32,
                    delay_ms,
                    include_pointer,
                    include_decorations,
                    include_shadow,
                    start_mode,
                    output.clone(),
                    service,
                ) {
                    return Some(0);
                }
            }
            AppCommand::StartRecording {
                mode,
                include_pointer,
                output,
            } => {
                eprintln!(
                    "SPECTACLE_MAIN_CMD start_recording mode={mode:?} pointer={include_pointer} output={output:?}"
                );
                spectacle_qt::main_runtime::start_recording(
                    mode as u8 as i32,
                    include_pointer,
                    output.as_deref().unwrap_or(""),
                );
                let kinds: Vec<&str> = actor
                    .active_keepalive_kinds()
                    .into_iter()
                    .map(|kind| kind.name())
                    .collect();
                eprintln!(
                    "SPECTACLE_MAIN_KEEPALIVE active={} kinds={}",
                    actor.keepalive_active(),
                    kinds.join(",")
                );
            }
            AppCommand::FinishRecording => {
                eprintln!("SPECTACLE_MAIN_CMD finish_recording");
                spectacle_qt::main_runtime::finish_recording();
                let kinds: Vec<&str> = actor
                    .active_keepalive_kinds()
                    .into_iter()
                    .map(|kind| kind.name())
                    .collect();
                eprintln!(
                    "SPECTACLE_MAIN_KEEPALIVE active={} kinds={}",
                    actor.keepalive_active(),
                    kinds.join(",")
                );
            }
            AppCommand::OpenUris { uris } => {
                eprintln!("SPECTACLE_MAIN_CMD open_uris uris={uris:?}");
            }
            AppCommand::PrintAndQuit { text } => {
                print!("{text}");
                return Some(0);
            }
            AppCommand::Quit => {
                if pending_capture.take().is_some()
                    && let Some(update) = actor.cancel_launcher_delay()
                {
                    emit_launcher_update(&update, service);
                }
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
    if cli.no_notify {
        spectacle_qt::main_runtime::set_no_notify(true);
    }

    // CAP-01/02: plataforma real (override → KWin → XCB → Null) e guarda
    // Wayland/KWin (código 1 em background/DBus; diálogo em GUI).
    let runtime_platform = capture_flow::detect_runtime_platform();
    if let Some(warning) = &runtime_platform.warning {
        eprintln!("{warning}");
    }
    let wayland_guard = spectacle_cli::wayland_kwin_guard(
        runtime_platform.is_wayland,
        runtime_platform.kwin_available,
        cli.background || cli.dbus,
    );
    if let Some(message) = wayland_guard.message {
        eprintln!("{message}");
        if let Some(code) = wayland_guard.exit_code {
            return ExitCode::from(code as u8);
        }
        spectacle_qt::main_runtime::show_error_message(message, 2);
    }
    let (grab_modes, shutter_modes) = capture_flow::platform_modes(&runtime_platform);
    spectacle_qt::main_runtime::apply_platform_modes(
        grab_modes.bits() as i32,
        shutter_modes.bits() as i32,
    );
    let screens_info = capture_flow::runtime_screens();
    let screen_count = screens_info.len();
    let screen_names = screens_info
        .iter()
        .map(|screen| screen.name.as_str())
        .collect::<Vec<_>>()
        .join(",");
    eprintln!(
        "SPECTACLE_MAIN_PLATFORM platform={} wayland={} x11={} kwin={} kwin_backend={} screens={} screen_names={} grab_bits={} shutter_bits={} qml_grab_bits={} qml_shutter_bits={}",
        runtime_platform.platform.class_name(),
        runtime_platform.is_wayland,
        runtime_platform.is_x11,
        runtime_platform.kwin_available,
        runtime_platform.kwin_backend.unwrap_or("none"),
        screen_count,
        screen_names,
        grab_modes.bits(),
        shutter_modes.bits(),
        spectacle_qt::core::current_grab_modes(),
        spectacle_qt::core::current_shutter_modes()
    );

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
    let mut actor = AppActor::new(grab_modes, shutter_modes);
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
    let mut pending_capture: Option<PendingCapture> = None;
    if let Some(code) = execute_commands(
        initial,
        &mut stats,
        &mut actor,
        &mut pending_capture,
        service.as_ref(),
    ) {
        return ExitCode::from(code as u8);
    }
    if background_capture && pending_capture.is_none() {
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
    let cancel_delay_after_ms = std::env::var("SPECTACLE_MAIN_CANCEL_DELAY_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    let request_capture_after_ms = std::env::var("SPECTACLE_MAIN_REQUEST_CAPTURE_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    let mut requested_probe_capture = false;
    let started = Instant::now();
    let mut had_window = spectacle_qt::main_runtime::window_count() > 0;
    let mut keepalive_logged = false;

    loop {
        if let Some(handle) = service.as_ref() {
            let queue: &EventQueue = handle.events();
            let pending = queue.len() as u32;
            if pending > 0 {
                stats.events += pending;
                let commands = actor.drain_queue(queue, &settings);
                if let Some(code) = execute_commands(
                    commands,
                    &mut stats,
                    &mut actor,
                    &mut pending_capture,
                    service.as_ref(),
                ) {
                    return ExitCode::from(code as u8);
                }
            }
        }
        spectacle_qt::main_runtime::process_events(10);
        if capture_flow::take_recording_finished() {
            actor.recording_finished();
            eprintln!("SPECTACLE_MAIN_RECORDING finished");
        }
        if let (Some(cancel_after), Some(pending)) =
            (cancel_delay_after_ms, pending_capture.as_ref())
            && pending.started.elapsed() >= Duration::from_millis(cancel_after)
        {
            eprintln!("SPECTACLE_MAIN_CANCEL_TRIGGER after_ms={cancel_after}");
            spectacle_qt::main_runtime::cancel_screenshot();
        }
        if advance_pending_capture(&mut actor, &mut pending_capture, service.as_ref()) {
            return ExitCode::SUCCESS;
        }
        if background_capture
            && pending_capture.is_none()
            && !actor.keepalive_active()
            && !spectacle_qt::main_runtime::keepalive_active()
        {
            for _ in 0..4 {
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
        if let Some(after_ms) = request_capture_after_ms
            && !requested_probe_capture
            && started.elapsed() >= Duration::from_millis(after_ms)
        {
            requested_probe_capture = true;
            let mode = spectacle_qt::config::capture_mode_to_i32(settings.gui.capture_mode);
            eprintln!("SPECTACLE_MAIN_PROBE_REQUEST_CAPTURE after_ms={after_ms} mode={mode}");
            capture_flow::request_capture(mode);
        }
        while let Some(mode) = capture_flow::take_pending_capture() {
            let capture_mode = spectacle_qt::config::capture_mode_from_i32(mode)
                .unwrap_or(spectacle_config::CaptureMode::AllScreens);
            let grab = resolve_grab_mode(capture_mode, grab_modes).unwrap_or(GrabMode::AllScreens);
            let settings = spectacle_qt::config::load_settings();
            eprintln!("SPECTACLE_MAIN_CMD capture_from_qml mode={mode} grab={grab:?}");
            stats.commands += 1;
            if schedule_or_run_capture(
                &mut actor,
                &mut pending_capture,
                grab as u8 as i32,
                (settings.gui.capture_delay * 1000.0).round() as i64,
                settings.gui.include_pointer,
                settings.gui.include_decorations,
                settings.gui.include_shadow,
                StartMode::Gui,
                None,
                service.as_ref(),
            ) {
                return ExitCode::SUCCESS;
            }
        }
        let windows = spectacle_qt::main_runtime::window_count();
        if windows > 0 {
            had_window = true;
        }
        let timed_out =
            probe_timeout.is_some_and(|ms| started.elapsed() >= Duration::from_millis(ms));
        if timed_out {
            let keepalive_kinds: Vec<&str> = actor
                .active_keepalive_kinds()
                .into_iter()
                .map(|kind| kind.name())
                .collect();
            eprintln!(
                "SPECTACLE_MAIN_PROBE result=timeout commands={} events={} dialogs={} windows={} primary={} recording={} keepalive={}",
                stats.commands,
                stats.events,
                spectacle_qt::main_runtime::dialog_visible(),
                windows,
                is_primary,
                recording_name(actor.recording_mode()),
                if keepalive_kinds.is_empty() {
                    "none".to_string()
                } else {
                    keepalive_kinds.join(",")
                },
            );
            spectacle_qt::main_runtime::shutdown();
            return ExitCode::SUCCESS;
        }
        let runtime_keepalive = spectacle_qt::main_runtime::keepalive_active();
        if had_window && windows == 0 {
            if actor.should_exit(
                had_window,
                windows,
                runtime_keepalive || pending_capture.is_some(),
            ) {
                return ExitCode::SUCCESS;
            }
            if !keepalive_logged {
                keepalive_logged = true;
                let kinds: Vec<&str> = actor
                    .active_keepalive_kinds()
                    .into_iter()
                    .map(|kind| kind.name())
                    .collect();
                eprintln!(
                    "SPECTACLE_MAIN_KEEPALIVE hold actor={} runtime={} pending={} kinds={}",
                    actor.keepalive_active(),
                    runtime_keepalive,
                    pending_capture.is_some(),
                    kinds.join(",")
                );
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
