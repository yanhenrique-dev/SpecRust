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
        if let Err(error) = clipboard::copy_image(&frame.rgba, frame.width, frame.height) {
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
        if let Err(error) = clipboard::copy_text(&text) {
            eprintln!("specrust-gpui: copy path failed: {error}");
            return ExitCode::from(1);
        }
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

fn run_gui_mode(settings: &Settings, plan: &ActivationPlan) -> ExitCode {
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
        ActionKind::DbusOnly => {
            eprintln!("specrust-gpui: modo D-Bus/instância única ainda não suportado no app GPUI");
            return ExitCode::from(1);
        }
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
                },
            }
        }
    };
    let probe_timeout_ms = std::env::var("SPECRUST_MAIN_PROBE_TIMEOUT_MS")
        .or_else(|_| std::env::var("SPECRUST_GPUI_PROBE_TIMEOUT_MS"))
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    i18n::init_default();
    run_gui(startup, probe_timeout_ms);
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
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
            if plan.start_mode == StartMode::Background {
                run_background(&settings, &plan)
            } else {
                run_gui_mode(&settings, &plan)
            }
        }
    }
}
