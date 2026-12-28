//! Binário `specrust-gpui`: CLI + app GPUI em Rust puro.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use specrust_cli::{Cli, ParsedAction, parse_argv, render_help, render_help_all};
use specrust_config::settings::path_to_file_url;
use specrust_gpui::app::{Startup, run_gui};
use specrust_gpui::capture::{self, GRAB_ALL_SCREENS};
use specrust_gpui::{config as app_config, export, i18n};

fn grab_mode_for_cli(cli: &Cli, settings: &specrust_config::Settings) -> i32 {
    if cli.region {
        capture::GRAB_REGION
    } else if cli.window_under_cursor || cli.transient_only {
        capture::GRAB_WINDOW_UNDER_CURSOR
    } else if cli.active_window {
        capture::GRAB_ACTIVE_WINDOW
    } else if cli.current {
        capture::GRAB_CURRENT_SCREEN
    } else if cli.scaled {
        capture::GRAB_ALL_SCREENS_SCALED
    } else if cli.fullscreen {
        GRAB_ALL_SCREENS
    } else {
        capture::grab_mode_for_capture_mode(settings.gui.capture_mode)
    }
}

fn run_background(cli: &Cli) -> ExitCode {
    let settings = app_config::load_settings();
    let grab_mode = grab_mode_for_cli(cli, &settings);
    let frame = match capture::capture(
        grab_mode,
        settings.gui.include_pointer,
        settings.gui.include_decorations,
        settings.gui.include_shadow,
    ) {
        Ok(frame) => frame,
        Err(error) => {
            eprintln!("specrust-gpui: capture failed: {error}");
            return ExitCode::from(1);
        }
    };
    let explicit = cli.output.as_deref().map(export::output_argument_path);
    let saved = match export::save_capture(&frame, &settings, explicit.as_deref()) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("specrust-gpui: export failed: {error}");
            return ExitCode::from(1);
        }
    };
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
        path_to_file_url(&saved)
    );
    ExitCode::SUCCESS
}

fn run_gui_mode(cli: &Cli) -> ExitCode {
    let settings = app_config::load_settings();
    let startup = if let Some(path) = cli.edit_existing.as_deref() {
        Startup::EditExisting(export::output_argument_path(path))
    } else {
        let has_mode = cli.fullscreen
            || cli.scaled
            || cli.current
            || cli.active_window
            || cli.window_under_cursor
            || cli.transient_only
            || cli.region;
        if has_mode && !cli.launch_only {
            Startup::AutoCapture(grab_mode_for_cli(cli, &settings))
        } else {
            Startup::Dialog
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
            if cli.background {
                run_background(&cli)
            } else {
                run_gui_mode(&cli)
            }
        }
    }
}
