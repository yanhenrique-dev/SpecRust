//! Probe offscreen da CLI Rust (F7.1): compara a ajuda ao oráculo C++
//! instalado, exercita as 23 opções + alias legado `-t`, precedência de modos,
//! defaults por modo, erros de parse, exportação e overrides de plataforma.
use std::collections::HashMap;

use specrust_capture::orchestration::{GrabModeSet, ShutterModes};
use specrust_cli::{
    ActionKind, Cli, CliErrorKind, ImagePlatform, ParsedAction, StartMode, VideoPlatform,
    author_text, export_actions, license_text, parse_argv, render_help, render_help_all, resolve,
    resolve_with_paths, select_image_platform, select_video_platform, version_text,
};
use specrust_config::{ClipboardGroup, DefaultLocations, KConfigFile, LaunchAction, Settings};
use specrust_domain::{ExportAction, GrabMode, RecordingMode};

const ORACLE_HELP_EN: &str = include_str!("../../../fixtures/help/spectacle-installed-help-en.txt");
const ORACLE_HELP_ALL_EN: &str =
    include_str!("../../../fixtures/help/spectacle-installed-help-all-en.txt");
const ORACLE_AUTHOR_EN: &str =
    include_str!("../../../fixtures/help/spectacle-installed-author-en.txt");
const ORACLE_LICENSE_EN: &str =
    include_str!("../../../fixtures/help/spectacle-installed-license-en.txt");

fn normalize_oracle_help(raw: &str, bin: &str) -> String {
    let raw_lines: Vec<&str> = raw.lines().collect();
    let mut out = String::new();
    out.push_str(&format!("Usage: {bin} [options]\n"));
    let mut index = 1;
    while index < raw_lines.len() {
        let line = raw_lines[index];
        index += 1;
        if line.contains("--transientonly") {
            while index < raw_lines.len()
                && raw_lines[index].starts_with("                                          ")
            {
                index += 1;
            }
            continue;
        }
        let normalized = line
            .replace("Spectacle", "SpecRust")
            .replace("spectacle", "specrust");
        out.push_str(&normalized);
        out.push('\n');
    }
    out
}

fn parse(args: &[&str]) -> Result<specrust_cli::Invocation, specrust_cli::CliError> {
    let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    parse_argv(&owned)
}

fn run(args: &[&str]) -> Cli {
    match parse(args).expect("parse should succeed").action {
        ParsedAction::Run(cli) => cli,
        other => panic!("expected Run, got {other:?}"),
    }
}

fn settings() -> Settings {
    Settings::from_kconfig(
        &KConfigFile::default(),
        &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
    )
}

fn plan(cli: &Cli, settings: &Settings) -> specrust_cli::ActivationPlan {
    resolve(
        cli,
        settings,
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(command) = args.next() {
        match command.as_str() {
            "--print-help" => {
                print!("{}", render_help("specrust"));
                return;
            }
            "--print-help-all" => {
                print!("{}", render_help_all("specrust"));
                return;
            }
            "--print-version" => {
                print!("{}", version_text());
                return;
            }
            "--print-author" => {
                print!("{}", author_text());
                return;
            }
            "--print-license" => {
                print!("{}", license_text());
                return;
            }
            _ => {}
        }
    }

    let mut pass = 0u32;
    let mut fail = 0u32;
    let mut check = |name: &str, condition: bool, detail: String| {
        if condition {
            pass += 1;
            println!("CLI_TEST PASS {name}");
        } else {
            fail += 1;
            println!("CLI_TEST FAIL {name} detail={detail}");
        }
    };

    // 1. Help/version/author/license against the installed C++ oracle (6.8.4
    // English output, minus the legacy -t alias removed in 6.8.80).
    let expected_help = normalize_oracle_help(ORACLE_HELP_EN, "specrust");
    let actual_help = render_help("specrust");
    let first_diff = expected_help
        .lines()
        .zip(actual_help.lines())
        .enumerate()
        .find(|(_, (expected, actual))| expected != actual)
        .map(|(index, (expected, actual))| {
            format!(
                "line {}: expected=[{expected}] actual=[{actual}]",
                index + 1
            )
        })
        .unwrap_or_default();
    check(
        "help_matches_oracle_snapshot",
        expected_help
            .split_whitespace()
            .eq(actual_help.split_whitespace()),
        format!(
            "expected_lines={} actual_lines={} {first_diff}",
            expected_help.lines().count(),
            actual_help.lines().count()
        ),
    );
    let expected_help_all = normalize_oracle_help(ORACLE_HELP_ALL_EN, "specrust");
    let actual_help_all = render_help_all("specrust");
    let first_diff_all = expected_help_all
        .lines()
        .zip(actual_help_all.lines())
        .enumerate()
        .find(|(_, (expected, actual))| expected != actual)
        .map(|(index, (expected, actual))| {
            format!(
                "line {}: expected=[{expected}] actual=[{actual}]",
                index + 1
            )
        })
        .unwrap_or_default();
    check(
        "help_all_matches_oracle_snapshot",
        expected_help_all
            .split_whitespace()
            .eq(actual_help_all.split_whitespace()),
        format!(
            "expected_lines={} actual_lines={} {first_diff_all}",
            expected_help_all.lines().count(),
            actual_help_all.lines().count()
        ),
    );
    check(
        "help_uses_binary_name",
        render_help("specrust").starts_with("Usage: specrust [options]\n"),
        String::new(),
    );
    check(
        "version_clear_about_rust_version_and_base",
        version_text().starts_with("specrust 3.2.0")
            && version_text().contains("base Spectacle 6.8.80"),
        version_text(),
    );
    let expected_author =
        ORACLE_AUTHOR_EN.replace("Spectacle was written by:", "SpecRust was written by:");
    check(
        "author_matches_oracle",
        author_text() == expected_author,
        format!("actual=[{}]", author_text()),
    );
    check(
        "license_matches_oracle",
        license_text() == ORACLE_LICENSE_EN,
        format!(
            "actual_len={} expected_len={}",
            license_text().len(),
            ORACLE_LICENSE_EN.len()
        ),
    );

    // 2. Every snapshot option individually (short forms + values).
    type CliGetter = fn(&Cli) -> bool;
    let single_short: &[(&str, CliGetter)] = &[
        ("-f", |c| c.fullscreen),
        ("-m", |c| c.current),
        ("-a", |c| c.active_window),
        ("-u", |c| c.window_under_cursor),
        ("-r", |c| c.region),
        ("-l", |c| c.launch_only),
        ("-g", |c| c.gui),
        ("-b", |c| c.background),
        ("-s", |c| c.dbus),
        ("-n", |c| c.no_notify),
        ("-c", |c| c.copy_image),
        ("-C", |c| c.copy_path),
        ("-w", |c| c.on_click),
        ("-i", |c| c.new_instance),
        ("-p", |c| c.pointer),
        ("-e", |c| c.no_decoration),
        ("-S", |c| c.no_shadow),
        ("-k", |c| c.release_capture),
    ];
    let mut short_failures = Vec::new();
    for (flag, getter) in single_short {
        let cli = run(&["specrust", flag]);
        if !getter(&cli) {
            short_failures.push(*flag);
        }
    }
    check(
        "all_short_boolean_options_parse",
        short_failures.is_empty(),
        format!("failed={short_failures:?}"),
    );
    let long_values = run(&[
        "specrust",
        "--scaled",
        "--record",
        "screen",
        "--output",
        "out.png",
        "--delay",
        "1200",
        "--edit-existing",
        "file.png",
        "--desktopfile",
        "foo.desktop",
    ]);
    check(
        "value_options_parse",
        long_values.scaled
            && long_values.record.as_deref() == Some("screen")
            && long_values.output.as_deref() == Some("out.png")
            && long_values.delay.as_deref() == Some("1200")
            && long_values.edit_existing.as_deref() == Some("file.png")
            && long_values.desktop_file.as_deref() == Some("foo.desktop")
            && long_values.desktop_file_name() == "foo.desktop",
        format!("{long_values:?}"),
    );
    let combined = run(&["specrust", "-bfcn", "-Rwindow", "-oout.webm"]);
    check(
        "combined_short_flags_and_attached_values",
        combined.background
            && combined.fullscreen
            && combined.copy_image
            && combined.no_notify
            && combined.record.as_deref() == Some("window")
            && combined.output.as_deref() == Some("out.webm"),
        format!("{combined:?}"),
    );

    // 3. Legacy -t alias: hidden from help, accepted with deprecation warning.
    let legacy = run(&["specrust", "-b", "-t"]);
    let legacy_plan = resolve(
        &legacy,
        &settings(),
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    );
    check(
        "legacy_transientonly_alias_hidden_and_warns",
        !render_help("specrust").contains("--transientonly")
            && legacy.transient_only
            && legacy_plan
                .warnings
                .iter()
                .any(|w| w.contains("--transientonly is deprecated"))
            && legacy_plan.grab_mode == Some(GrabMode::TransientWithParent),
        format!(
            "warnings={:?} grab={:?}",
            legacy_plan.warnings, legacy_plan.grab_mode
        ),
    );

    // 4. Parse errors: upstream-style messages and exit code 1.
    let unknown = parse(&["specrust", "-x"]).unwrap_err();
    let missing_short = parse(&["specrust", "-R"]).unwrap_err();
    let missing_long = parse(&["specrust", "--record"]).unwrap_err();
    let unexpected = parse(&["specrust", "foo"]).unwrap_err();
    check(
        "parse_errors_match_qcommandlineparser_shape",
        unknown.exit_code() == 1
            && unknown.kind == CliErrorKind::UnknownOption("x".to_string())
            && unknown.message("specrust") == "specrust: Unknown option 'x'.\n"
            && missing_short.exit_code() == 1
            && missing_short.message("specrust") == "specrust: Missing value after '-R'.\n"
            && missing_long.message("specrust") == "specrust: Missing value after '--record'.\n"
            && unexpected.exit_code() == 1
            && unexpected.kind == CliErrorKind::UnexpectedValue("foo".to_string())
            && unexpected.message("specrust") == "specrust: Unexpected value: foo\n",
        format!(
            "unknown={} missing_short={} missing_long={} unexpected={}",
            unknown.message("specrust").trim(),
            missing_short.message("specrust").trim(),
            missing_long.message("specrust").trim(),
            unexpected.message("specrust").trim()
        ),
    );

    // 5. Start mode precedence.
    let mode = |args: &[&str]| plan(&run(args), &settings()).start_mode;
    let mode_cases: HashMap<&str, StartMode> = HashMap::from([
        ("default", mode(&["specrust"])),
        ("background", mode(&["specrust", "-b"])),
        ("dbus", mode(&["specrust", "-s"])),
        ("background_over_dbus", mode(&["specrust", "-b", "-s"])),
        ("gui_over_background", mode(&["specrust", "-g", "-b"])),
        ("launchonly_over_dbus", mode(&["specrust", "-l", "-s"])),
        (
            "edit_existing_over_background",
            mode(&["specrust", "-E", "missing.png", "-b"]),
        ),
        ("new_instance_keeps_mode", mode(&["specrust", "-i"])),
    ]);
    check(
        "start_mode_precedence",
        mode_cases.get("default") == Some(&StartMode::Gui)
            && mode_cases.get("background") == Some(&StartMode::Background)
            && mode_cases.get("dbus") == Some(&StartMode::Dbus)
            && mode_cases.get("background_over_dbus") == Some(&StartMode::Background)
            && mode_cases.get("gui_over_background") == Some(&StartMode::Gui)
            && mode_cases.get("launchonly_over_dbus") == Some(&StartMode::Gui)
            && mode_cases.get("edit_existing_over_background") == Some(&StartMode::Gui)
            && mode_cases.get("new_instance_keeps_mode") == Some(&StartMode::Gui),
        format!("{mode_cases:?}"),
    );

    // 6. Per-mode defaults (Background ignores GUI settings; GUI/DBus use them).
    let mut gui_settings = settings();
    gui_settings.gui.capture_on_click = true;
    gui_settings.gui.include_pointer = true;
    gui_settings.gui.include_decorations = false;
    gui_settings.gui.include_shadow = false;
    let bg_plan = resolve(
        &run(&["specrust", "-b"]),
        &gui_settings,
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    );
    let gui_plan = resolve(
        &run(&["specrust", "-m"]),
        &gui_settings,
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    );
    let kwin_click = resolve(
        &run(&["specrust", "-b", "-w"]),
        &settings(),
        GrabModeSet::kwin(2),
        ShutterModes::kwin(),
        false,
    );
    check(
        "per_mode_defaults_and_shutter_capability",
        !bg_plan.on_click
            && !bg_plan.include_pointer
            && bg_plan.include_decorations
            && bg_plan.include_shadow
            && bg_plan.grab_mode == Some(GrabMode::AllScreens)
            && gui_plan.on_click
            && gui_plan.delay_ms == -1
            && gui_plan.include_pointer
            && !gui_plan.include_decorations
            && !gui_plan.include_shadow
            && gui_plan.grab_mode == Some(GrabMode::CurrentScreen)
            && !kwin_click.on_click
            && kwin_click.delay_ms == 0,
        format!("bg={bg_plan:?} gui={gui_plan:?} kwin_click={kwin_click:?}"),
    );
    let delay_ok = plan(&run(&["specrust", "-b", "-d", "750"]), &settings());
    let delay_invalid = plan(&run(&["specrust", "-b", "-d", "abc"]), &settings());
    let delay_click = plan(&run(&["specrust", "-b", "-w", "-d", "999"]), &settings());
    check(
        "delay_parsing_and_onclick_invalidation",
        delay_ok.delay_ms == 750
            && delay_invalid.delay_ms == 0
            && delay_click.on_click
            && delay_click.delay_ms == -1,
        format!(
            "delay={} invalid={} click={}/{}",
            delay_ok.delay_ms, delay_invalid.delay_ms, delay_click.on_click, delay_click.delay_ms
        ),
    );

    // 7. Capture modes + scaled warning.
    let grab = |args: &[&str]| plan(&run(args), &settings()).grab_mode;
    let scaled = plan(&run(&["specrust", "-b", "--scaled"]), &settings());
    check(
        "capture_modes_and_scaled_warning",
        grab(&["specrust", "-f"]) == Some(GrabMode::AllScreens)
            && grab(&["specrust", "-f", "--scaled"]) == Some(GrabMode::AllScreensScaled)
            && grab(&["specrust", "-m"]) == Some(GrabMode::CurrentScreen)
            && grab(&["specrust", "-a"]) == Some(GrabMode::ActiveWindow)
            && grab(&["specrust", "-r"]) == Some(GrabMode::PerScreenImageNative)
            && grab(&["specrust", "-u"]) == Some(GrabMode::TransientWithParent)
            && scaled
                .warnings
                .iter()
                .any(|w| w.contains("--scaled is only allowed")),
        format!(
            "f={:?} scaled_mode={:?} m={:?} a={:?} r={:?} u={:?} warnings={:?}",
            grab(&["specrust", "-f"]),
            grab(&["specrust", "-f", "--scaled"]),
            grab(&["specrust", "-m"]),
            grab(&["specrust", "-a"]),
            grab(&["specrust", "-r"]),
            grab(&["specrust", "-u"]),
            scaled.warnings
        ),
    );
    let kwin_under_cursor = resolve(
        &run(&["specrust", "-u"]),
        &settings(),
        GrabModeSet::kwin(2),
        ShutterModes::kwin(),
        false,
    );
    check(
        "under_cursor_backend_fallback_window_or_transient",
        kwin_under_cursor.grab_mode == Some(GrabMode::WindowUnderCursor),
        format!("{:?}", kwin_under_cursor.grab_mode),
    );

    // 8. Recording modes + invalid mode + pointer defaults.
    let record = |mode: &str| plan(&run(&["specrust", "-b", "-R", mode]), &settings());
    let r = record("r");
    let s = record("screen");
    let w = record("W");
    let invalid = record("z");
    let mut video_settings = settings();
    video_settings.gui.video_include_pointer = true;
    let gui_record = resolve(
        &run(&["specrust", "-R", "region"]),
        &video_settings,
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    );
    check(
        "record_modes_and_invalid_quit",
        r.recording_mode == Some(RecordingMode::Region)
            && r.video_mode
            && r.action == ActionKind::RecordVideo
            && s.recording_mode == Some(RecordingMode::Screen)
            && w.recording_mode == Some(RecordingMode::Window)
            && invalid.action == ActionKind::Quit
            && invalid.quit_without_action()
            && invalid
                .warnings
                .iter()
                .any(|warning| warning == "z is not a valid mode for --record")
            && gui_record.video_mode
            && gui_record.include_pointer
            && gui_record.action == ActionKind::RecordVideo,
        format!(
            "r={:?} s={:?} w={:?} invalid={:?}/{:?} gui_ptr={}",
            r.recording_mode,
            s.recording_mode,
            w.recording_mode,
            invalid.action,
            invalid.warnings,
            gui_record.include_pointer
        ),
    );

    // 9. Launch-only / DoNotTakeScreenshot / edit-existing / DBus actions.
    let mut dialog_settings = settings();
    dialog_settings.general.launch_action = LaunchAction::DoNotTakeScreenshot;
    let dialog_plan = resolve(
        &Cli::default(),
        &dialog_settings,
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    );
    let launch_fullscreen = resolve(
        &run(&["specrust", "-l", "-f"]),
        &settings(),
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
        false,
    );
    let temp_path = std::env::temp_dir().join(format!(
        "specrust-cli-probe-{}-edit.png",
        std::process::id()
    ));
    std::fs::write(&temp_path, b"png").expect("write temp image");
    let edit_existing = resolve_with_paths(
        &run(&[
            "specrust",
            "-E",
            temp_path.to_str().unwrap(),
            "-b",
            "-R",
            "screen",
        ]),
        &settings(),
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
    );
    let edit_missing = resolve_with_paths(
        &run(&["specrust", "-E", "/definitely/not/here.png"]),
        &settings(),
        GrabModeSet::xcb(2),
        ShutterModes::BOTH,
    );
    let _ = std::fs::remove_file(&temp_path);
    let dbus_plan = plan(&run(&["specrust", "-s"]), &settings());
    check(
        "gui_dialog_launchonly_edit_existing_and_dbus_actions",
        dialog_plan.action == ActionKind::OpenDialog
            && launch_fullscreen.action == ActionKind::OpenDialog
            && edit_existing.action == ActionKind::EditExisting
            && edit_existing.is_edit_existing()
            && edit_existing.start_mode == StartMode::Gui
            && !edit_existing.video_mode
            && edit_missing.action == ActionKind::CaptureImage
            && edit_missing.edit_existing.is_none()
            && dbus_plan.start_mode == StartMode::Dbus
            && dbus_plan.action == ActionKind::DbusOnly,
        format!(
            "dialog={:?} launch_fullscreen={:?} edit={:?} edit_missing={:?} dbus={:?}/{:?}",
            dialog_plan.action,
            launch_fullscreen.action,
            edit_existing.action,
            edit_missing.action,
            dbus_plan.start_mode,
            dbus_plan.action
        ),
    );

    // 10. Remaining flags/export/output/new-instance/release-capture/desktopfile.
    let flags_plan = plan(
        &run(&[
            "specrust",
            "-b",
            "-n",
            "-o",
            "out.png",
            "-c",
            "-C",
            "-i",
            "-k",
            "--desktopfile",
            "org.example.desktop",
        ]),
        &settings(),
    );
    let mut export_settings = settings();
    export_settings.general.auto_save_image = true;
    export_settings.general.clipboard_group = ClipboardGroup::PostScreenshotCopyLocation;
    let gui_export_plan = plan(&Cli::default(), &export_settings);
    let bg_output_actions = export_actions(&flags_plan, &settings());
    let gui_actions = export_actions(&gui_export_plan, &export_settings);
    let bg_copy_plan = plan(&run(&["specrust", "-b", "-c"]), &settings());
    let bg_copy_actions = export_actions(&bg_copy_plan, &settings());
    check(
        "remaining_flags_and_export_actions",
        flags_plan.no_notify
            && flags_plan.output.as_deref() == Some("out.png")
            && flags_plan.copy_image
            && flags_plan.copy_path
            && flags_plan.new_instance
            && flags_plan.release_capture
            && flags_plan.desktop_file.as_deref() == Some("org.example.desktop")
            && bg_output_actions.contains(ExportAction::SAVE)
            && gui_actions.contains(ExportAction::SAVE)
            && gui_actions.contains(ExportAction::COPY_PATH)
            && bg_copy_actions.contains(ExportAction::COPY_IMAGE),
        format!(
            "flags={flags_plan:?} bg_actions={:?} gui_actions={:?} bg_copy_actions={:?}",
            bg_output_actions, gui_actions, bg_copy_actions
        ),
    );

    // 11. Platform override environment variables.
    let forced_kwin = select_image_platform(Some("ImagePlatformKWin"), false, false, "");
    let forced_xcb = select_image_platform(Some("ImagePlatformXcb"), false, false, "");
    let forced_null = select_image_platform(Some("ImagePlatformNull"), true, true, "x11");
    let invalid_image = select_image_platform(Some("Bogus"), true, false, "wayland");
    let auto_x11 = select_image_platform(None, false, true, "x11");
    let auto_wayland_xwayland = select_image_platform(None, false, true, "wayland");
    let forced_video = select_video_platform(Some("VideoPlatformWayland"), false, true);
    let forced_video_null = select_video_platform(Some("VideoPlatformNull"), true, false);
    let invalid_video = select_video_platform(Some("Nope"), true, false);
    let x11_video = select_video_platform(None, false, true);
    check(
        "platform_env_overrides_and_fallbacks",
        forced_kwin.platform == ImagePlatform::KWin
            && forced_xcb.platform == ImagePlatform::Xcb
            && forced_null.platform == ImagePlatform::Null
            && invalid_image.platform == ImagePlatform::KWin
            && invalid_image.warning.as_deref()
                == Some("SPECRUST_IMAGE_PLATFORM: Bogus is invalid")
            && auto_x11.platform == ImagePlatform::Xcb
            && auto_wayland_xwayland.platform == ImagePlatform::Null
            && forced_video.platform == VideoPlatform::Wayland
            && forced_video.warning.is_none()
            && forced_video_null.platform == VideoPlatform::Null
            && invalid_video.platform == VideoPlatform::Wayland
            && invalid_video.warning.as_deref() == Some("SPECRUST_VIDEO_PLATFORM: Nope is invalid")
            && x11_video.platform == VideoPlatform::Null
            && x11_video.message.as_deref() == Some("Screen recording is not available on X11."),
        format!(
            "image={:?}/{:?}/{:?}/{:?}/{:?}/{:?} video={:?}/{:?}/{:?}/{:?}",
            forced_kwin.platform,
            forced_xcb.platform,
            forced_null.platform,
            invalid_image.platform,
            auto_x11.platform,
            auto_wayland_xwayland.platform,
            forced_video.platform,
            forced_video_null.platform,
            invalid_video.platform,
            x11_video.platform
        ),
    );

    println!("CLI_TEST_RESULT pass={pass} fail={fail}");
    std::process::exit(if fail == 0 { 0 } else { 1 });
}
