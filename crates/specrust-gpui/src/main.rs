//! Binário `specrust-gpui`: CLI + app GPUI em Rust puro.
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::time::Duration;

use specrust_cli::{
    ActionKind, ActivationPlan, Cli, ParsedAction, StartMode, export_actions, parse_argv,
    render_help, render_help_all, resolve_with_paths,
};
use specrust_config::Settings;
use specrust_domain::ExportAction;
use specrust_gpui::app::{AutoCapturePolicy, Startup, run_gui};
use specrust_gpui::capture::{self, GRAB_ALL_SCREENS};
use specrust_gpui::{clipboard, config as app_config, export, i18n, notifications};
use specrust_ipc::{
    ActionRequest, IpcEvent, KGlobalAccelClient, ServiceHandle, ServiceNames, UniqueOutcome,
    parse_pressed_signal, start_unique_service,
};

fn resolve_plan(cli: &Cli, settings: &Settings) -> ActivationPlan {
    let runtime = capture::detect_runtime_platform();
    let screens = capture::runtime_screens(runtime.is_x11);
    let (grab_modes, shutter_modes) =
        capture::platform_modes_for(runtime.platform, screens.len(), None);
    resolve_with_paths(cli, settings, grab_modes, shutter_modes)
}

fn grab_mode_for_plan(plan: &ActivationPlan) -> i32 {
    plan.grab_mode
        .map(capture::grab_bits_for_grab_mode)
        .unwrap_or(GRAB_ALL_SCREENS)
}

fn notify_unless_silent(plan: &ActivationPlan, title: &str, body: &str) {
    if !plan.no_notify {
        let _ = notifications::notify(title, body);
    }
}

fn run_background(settings: &Settings, plan: &ActivationPlan) -> ExitCode {
    if plan.action == ActionKind::RecordVideo {
        eprintln!(
            "specrust-gpui: gravação em segundo plano não é suportada; use --record screen na janela do app"
        );
        return ExitCode::from(1);
    }
    if plan.action == ActionKind::Quit {
        return ExitCode::from(1);
    }
    if plan.delay_ms > 0 {
        std::thread::sleep(Duration::from_millis(plan.delay_ms as u64));
    }
    let frame = match capture::capture(
        grab_mode_for_plan(plan),
        plan.include_pointer,
        plan.include_decorations,
        plan.include_shadow,
    ) {
        Ok(frame) => frame,
        Err(error) => {
            eprintln!("specrust-gpui: capture failed: {error}");
            return ExitCode::from(1);
        }
    };
    let actions = export_actions(plan, settings);
    let mut clipboard_owner = clipboard::ClipboardOwner::new();
    let mut saved_path = None;
    if actions.contains(ExportAction::SAVE) {
        let explicit = plan.output.as_deref().map(export::output_argument_path);
        match export::save_capture(&frame, settings, explicit.as_deref()) {
            Ok(path) => {
                notify_unless_silent(
                    plan,
                    "Captura salva",
                    &format!("Salvo em {}", path.display()),
                );
                saved_path = Some(path);
            }
            Err(error) => {
                eprintln!("specrust-gpui: export failed: {error}");
                return ExitCode::from(1);
            }
        }
    }
    if actions.contains(ExportAction::COPY_IMAGE) {
        if let Err(error) = clipboard_owner.copy_image(&frame.rgba, frame.width, frame.height) {
            eprintln!("specrust-gpui: copy image failed: {error}");
            return ExitCode::from(1);
        }
        notify_unless_silent(
            plan,
            "Captura copiada",
            "Imagem copiada para a área de transferência",
        );
    }
    if actions.contains(ExportAction::COPY_PATH) {
        let Some(path) = saved_path.as_ref() else {
            eprintln!("specrust-gpui: copy path failed: nenhum arquivo salvo");
            return ExitCode::from(1);
        };
        let text = path.to_string_lossy().into_owned();
        if let Err(error) = clipboard_owner.copy_text(&text) {
            eprintln!("specrust-gpui: copy path failed: {error}");
            return ExitCode::from(1);
        }
    }
    // Processo curto: transfere a posse antes de sair para o helper sobreviver.
    if let Err(error) = clipboard_owner.prepare_quit() {
        eprintln!("specrust-gpui: clipboard handoff failed: {error}");
        return ExitCode::from(1);
    }
    let output = saved_path
        .as_deref()
        .map(specrust_config::settings::path_to_file_url)
        .unwrap_or_default();
    eprintln!(
        "SPECRUST_MAIN_CAPTURE_RESULT backend={} ok=true width={} height={} scale={} logical={},{} sub_geometries={} screen={} viewer=false output={}",
        frame.backend,
        frame.width,
        frame.height,
        frame.scale,
        frame.logical_x,
        frame.logical_y,
        frame.sub_geometries_string(),
        frame.screen.as_deref().unwrap_or(""),
        output
    );
    ExitCode::SUCCESS
}

fn setup_kglobalaccel(handle: &ServiceHandle, is_wayland: bool) {
    if std::env::var_os("SPECRUST_MAIN_NO_KGLOBALACCEL").is_some() {
        return;
    }
    match KGlobalAccelClient::connect() {
        Ok(mut client) => {
            client.set_wayland(is_wayland);
            match client.register_missing_defaults() {
                Ok(registered) => {
                    eprintln!("SPECRUST_MAIN_KGLOBALACCEL registered={}", registered.len());
                    if let Ok(iter) = client.pressed_iterator() {
                        let queue = handle.events().clone();
                        std::thread::spawn(move || {
                            for message in iter {
                                if let Ok(pressed) = parse_pressed_signal(&message) {
                                    queue.push(IpcEvent::Action(ActionRequest {
                                        action_name: pressed.action_id,
                                        parameter: Vec::new(),
                                        platform_data: Default::default(),
                                    }));
                                }
                            }
                        });
                    }
                }
                Err(error) => eprintln!("SPECRUST_MAIN_KGLOBALACCEL unavailable={error}"),
            }
        }
        Err(error) => eprintln!("SPECRUST_MAIN_KGLOBALACCEL unavailable={error}"),
    }
}

/// Só a instância persistente (GUI/daemon) configura KGlobalAccel. Invocações
/// one-shot (`--background`, `--quit`, `--new-instance`) não registram nem
/// alteram atalhos globais.
pub fn should_configure_kglobalaccel(cli: &Cli, plan: &ActivationPlan) -> bool {
    !cli.new_instance && plan.start_mode != StartMode::Background && plan.action != ActionKind::Quit
}

fn start_service(
    cli: &Cli,
    args: &[String],
    configure_kglobalaccel: bool,
) -> Result<Option<ServiceHandle>, i32> {
    let working_dir = std::env::current_dir()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let names = ServiceNames::default();
    match start_unique_service(&names, cli.new_instance, args, &working_dir) {
        Ok(UniqueOutcome::Primary(handle)) => {
            eprintln!(
                "SPECRUST_MAIN_READY primary=true unique={} public={}",
                handle.names().unique,
                handle.names().public
            );
            let _ = specrust_ipc::emit_unity_launcher_update(
                handle.connection(),
                "org.specrust.SpecRust",
                &specrust_ipc::reset_properties(),
            );
            if configure_kglobalaccel {
                let runtime = capture::detect_runtime_platform();
                setup_kglobalaccel(&handle, runtime.is_wayland);
            }
            Ok(Some(handle))
        }
        Ok(UniqueOutcome::Forwarded { exit_status }) => Err(exit_status.clamp(0, 255)),
        Ok(UniqueOutcome::Independent) => {
            eprintln!("SPECRUST_MAIN_READY primary=false new_instance=true");
            Ok(None)
        }
        Err(error) => {
            eprintln!("specrust-gpui: D-Bus service unavailable: {error}");
            eprintln!("SPECRUST_MAIN_READY primary=false no_dbus=true");
            Ok(None)
        }
    }
}

fn run_gui_mode(
    settings: &Settings,
    plan: &ActivationPlan,
    service: Option<ServiceHandle>,
) -> ExitCode {
    let startup = match plan.action {
        ActionKind::Quit => return ExitCode::from(1),
        ActionKind::RecordVideo => {
            if plan.start_mode == StartMode::Background {
                eprintln!(
                    "specrust-gpui: gravação em segundo plano não é suportada; use a janela do app (--record screen sem --background)"
                );
                return ExitCode::from(1);
            }
            let mode = plan
                .recording_mode
                .unwrap_or(specrust_domain::RecordingMode::Screen);
            Startup::Record {
                mode,
                output: plan.output.clone(),
            }
        }
        ActionKind::DbusOnly => Startup::Daemon,
        ActionKind::EditExisting => {
            let path = plan.edit_existing.as_deref().unwrap_or_default();
            Startup::EditExisting(export::output_argument_path(path))
        }
        ActionKind::OpenDialog => Startup::Dialog,
        ActionKind::CaptureImage => {
            if plan.start_mode == StartMode::Background {
                return run_background(settings, plan);
            }
            let actions = export_actions(plan, settings);
            Startup::AutoCapture {
                grab_mode: grab_mode_for_plan(plan),
                policy: AutoCapturePolicy {
                    include_pointer: plan.include_pointer,
                    include_decorations: plan.include_decorations,
                    include_shadow: plan.include_shadow,
                    save: actions.contains(ExportAction::SAVE),
                    copy_image: actions.contains(ExportAction::COPY_IMAGE),
                    copy_path: actions.contains(ExportAction::COPY_PATH),
                    no_notify: plan.no_notify,
                    explicit_output: plan.output.as_deref().map(export::output_argument_path),
                },
            }
        }
    };
    let probe_timeout_ms = std::env::var("SPECRUST_MAIN_PROBE_TIMEOUT_MS")
        .or_else(|_| std::env::var("SPECRUST_GPUI_PROBE_TIMEOUT_MS"))
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    i18n::init_default();
    run_gui(startup, probe_timeout_ms, service);
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if let Some(path) = clipboard::clipboard_serve_path_from_args(&args) {
        return match clipboard::run_clipboard_serve(&path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("specrust-gpui: clipboard-serve failed: {error}");
                ExitCode::from(1)
            }
        };
    }
    let invocation = match parse_argv(&args) {
        Ok(invocation) => invocation,
        Err(error) => {
            eprint!(
                "{}",
                error.message(args.first().map(String::as_str).unwrap_or("specrust"))
            );
            return ExitCode::from(1);
        }
    };
    match invocation.action {
        ParsedAction::Help => {
            print!("{}", render_help(&invocation.bin));
            ExitCode::SUCCESS
        }
        ParsedAction::HelpAll => {
            print!("{}", render_help_all(&invocation.bin));
            ExitCode::SUCCESS
        }
        ParsedAction::Version => {
            print!("{}", specrust_cli::version_text());
            ExitCode::SUCCESS
        }
        ParsedAction::Author => {
            print!("{}", specrust_cli::author_text());
            ExitCode::SUCCESS
        }
        ParsedAction::License => {
            print!("{}", specrust_cli::license_text());
            ExitCode::SUCCESS
        }
        ParsedAction::Run(cli) => {
            let settings = app_config::load_settings();
            let plan = resolve_plan(&cli, &settings);
            for warning in &plan.warnings {
                eprintln!("specrust-gpui: {warning}");
            }
            let configure_kglobalaccel = should_configure_kglobalaccel(&cli, &plan);
            let service = match start_service(&cli, &args, configure_kglobalaccel) {
                Ok(service) => service,
                Err(exit_status) => return ExitCode::from(exit_status as u8),
            };
            if plan.start_mode == StartMode::Background {
                run_background(&settings, &plan)
            } else {
                run_gui_mode(&settings, &plan, service)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use specrust_capture::orchestration::{GrabModeSet, ShutterModes};

    fn plan_for(args: &[&str]) -> (Cli, ActivationPlan) {
        let strings: Vec<String> = args.iter().map(|value| (*value).to_string()).collect();
        let invocation = parse_argv(&strings).unwrap();
        let ParsedAction::Run(cli) = invocation.action else {
            panic!("expected Run invocation");
        };
        let settings = app_config::load_settings();
        let plan = resolve_with_paths(&cli, &settings, GrabModeSet::xcb(2), ShutterModes::BOTH);
        (cli, plan)
    }

    #[test]
    fn one_shot_background_and_quit_never_configure_kglobalaccel() {
        for args in [
            vec!["specrust", "--background", "-f"],
            vec!["specrust", "--background", "-f", "-c"],
            vec!["specrust", "--new-instance", "--background", "-f"],
            vec!["specrust", "-R", "invalid"],
        ] {
            let (cli, plan) = plan_for(&args);
            assert!(
                !should_configure_kglobalaccel(&cli, &plan),
                "KGlobalAccel não deve ser configurado para {args:?}"
            );
        }
        for args in [
            vec!["specrust"],
            vec!["specrust", "-f"],
            vec!["specrust", "-R", "screen"],
        ] {
            let (cli, plan) = plan_for(&args);
            assert!(
                should_configure_kglobalaccel(&cli, &plan),
                "instância persistente deve configurar KGlobalAccel para {args:?}"
            );
        }
    }
}
