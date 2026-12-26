//! Activation plan resolution (port of `SpectacleCore::activate` decision logic).
//!
//! Resolves parsed CLI options against `spectaclerc` settings and backend
//! capabilities (supported grab/shutter modes), producing the same start mode,
//! per-mode defaults, capture/record action, warnings and export flags as the
//! upstream C++ implementation.

use std::path::Path;

use spectacle_capture::orchestration::{GrabModeSet, ShutterModes, resolve_grab_mode};
use spectacle_config::{LaunchAction, Settings};
use spectacle_domain::{CaptureMode, ExportAction, GrabMode, RecordingMode};
use spectacle_export::{AutoExportSettings, CliExportOptions};

use crate::options::Cli;

/// `SpectacleCore::StartMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMode {
    Gui,
    Background,
    Dbus,
}

impl From<StartMode> for spectacle_export::StartMode {
    fn from(value: StartMode) -> Self {
        match value {
            StartMode::Gui => Self::Gui,
            StartMode::Background => Self::Background,
            StartMode::Dbus => Self::Dbus,
        }
    }
}

/// Effective action after CLI/settings resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// `-E` with an existing file: open the viewer/annotation editor.
    EditExisting,
    /// Open the empty DialogPage (`-l` or launchAction=DoNotTakeScreenshot).
    OpenDialog,
    /// Take a screenshot immediately (GUI or background).
    CaptureImage,
    /// Start a screen recording (`-R`).
    RecordVideo,
    /// D-Bus activation mode: wait for method calls.
    DbusOnly,
    /// Invalid `--record` mode: warn and quit without capturing.
    Quit,
}

/// Fully resolved activation parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationPlan {
    pub start_mode: StartMode,
    pub action: ActionKind,
    pub video_mode: bool,
    pub recording_mode: Option<RecordingMode>,
    pub grab_mode: Option<GrabMode>,
    pub on_click: bool,
    /// `-1` means on-click requested (invalidates delay); otherwise >= 0 ms.
    pub delay_ms: i64,
    pub include_pointer: bool,
    pub include_decorations: bool,
    pub include_shadow: bool,
    pub output: Option<String>,
    pub edit_existing: Option<String>,
    pub release_capture: bool,
    pub new_instance: bool,
    pub no_notify: bool,
    pub copy_image: bool,
    pub copy_path: bool,
    pub launch_only: bool,
    pub desktop_file: Option<String>,
    pub warnings: Vec<String>,
    pub has_cli_options: bool,
}

impl ActivationPlan {
    pub fn quit_without_action(&self) -> bool {
        matches!(self.action, ActionKind::Quit)
    }

    /// True when the upstream `activate` would return early after opening the
    /// existing file (`-E`).
    pub fn is_edit_existing(&self) -> bool {
        matches!(self.action, ActionKind::EditExisting)
    }
}

fn edit_existing_path_exists(input: &str) -> bool {
    let path = input.strip_prefix("file://").unwrap_or(input);
    Path::new(path).exists()
}

fn cli_grab_mode(cli: &Cli, supported_grab_modes: GrabModeSet) -> Option<GrabMode> {
    // Order matches SpectacleCore::activate's cliGrabMode lambda.
    if cli.fullscreen {
        Some(if cli.scaled {
            GrabMode::AllScreensScaled
        } else {
            GrabMode::AllScreens
        })
    } else if cli.current {
        Some(GrabMode::CurrentScreen)
    } else if cli.active_window {
        Some(GrabMode::ActiveWindow)
    } else if cli.region {
        Some(GrabMode::PerScreenImageNative)
    } else if cli.window_under_cursor || cli.transient_only {
        resolve_grab_mode(CaptureMode::WindowUnderCursor, supported_grab_modes)
    } else {
        None
    }
}

fn launch_action_grab_mode(
    launch_action: LaunchAction,
    capture_mode: CaptureMode,
    supported_grab_modes: GrabModeSet,
) -> Option<GrabMode> {
    match launch_action {
        LaunchAction::TakeRectangularScreenshot => Some(GrabMode::PerScreenImageNative),
        LaunchAction::TakeFullscreenScreenshot => Some(GrabMode::AllScreens),
        LaunchAction::UseLastUsedCaptureMode => {
            resolve_grab_mode(capture_mode, supported_grab_modes)
        }
        LaunchAction::DoNotTakeScreenshot => None,
    }
}

fn parse_record_mode(input: &str) -> Option<RecordingMode> {
    let lower = input.to_ascii_lowercase();
    if lower.starts_with('s') {
        Some(RecordingMode::Screen)
    } else if lower.starts_with('w') {
        Some(RecordingMode::Window)
    } else if lower.starts_with('r') {
        Some(RecordingMode::Region)
    } else {
        None
    }
}

/// Resolve CLI options against settings and backend capabilities.
///
/// `edit_existing_exists` mirrors `QFileInfo::exists()` for `-E`.
pub fn resolve(
    cli: &Cli,
    settings: &Settings,
    supported_grab_modes: GrabModeSet,
    supported_shutter_modes: ShutterModes,
    edit_existing_exists: bool,
) -> ActivationPlan {
    let mut warnings = Vec::new();
    if cli.transient_only {
        warnings.push(
            "-t/--transientonly is deprecated and will be removed in a future version; use \
             -u/--windowundercursor instead"
                .to_string(),
        );
    }

    // Start mode precedence: -g, -l and -E force GUI; otherwise Background
    // takes precedence over DBus.
    let start_mode = if !cli.gui && !cli.launch_only && cli.edit_existing.is_none() {
        if cli.background {
            StartMode::Background
        } else if cli.dbus {
            StartMode::Dbus
        } else {
            StartMode::Gui
        }
    } else {
        StartMode::Gui
    };

    // Per-mode defaults for shutter/pointer/decoration/shadow.
    let (mut on_click, include_decorations, mut include_pointer, include_shadow) =
        if start_mode == StartMode::Background {
            (
                cli.on_click,
                !cli.no_decoration,
                cli.pointer,
                !cli.no_shadow,
            )
        } else {
            (
                settings.gui.capture_on_click || cli.on_click,
                settings.gui.include_decorations && !cli.no_decoration,
                settings.gui.include_pointer || cli.pointer,
                settings.gui.include_shadow && !cli.no_shadow,
            )
        };
    on_click &= supported_shutter_modes.contains(ShutterModes::ON_CLICK);

    let delay_ms = if on_click {
        -1
    } else if let Some(raw) = cli.delay.as_deref() {
        raw.trim().parse::<i64>().unwrap_or(0)
    } else {
        0
    };

    let has_cli_options = cli.has_any_option();

    // -E existing file returns early before output/grab/scaled/record logic.
    if cli.edit_existing.is_some() && edit_existing_exists {
        return ActivationPlan {
            start_mode: StartMode::Gui,
            action: ActionKind::EditExisting,
            video_mode: false,
            recording_mode: None,
            grab_mode: None,
            on_click,
            delay_ms,
            include_pointer,
            include_decorations,
            include_shadow,
            output: None,
            edit_existing: cli.edit_existing.clone(),
            release_capture: false,
            new_instance: cli.new_instance,
            no_notify: cli.no_notify,
            copy_image: cli.copy_image,
            copy_path: cli.copy_path,
            launch_only: cli.launch_only,
            desktop_file: cli.desktop_file.clone(),
            warnings,
            has_cli_options,
        };
    }
    let edit_existing = None;

    let output = cli
        .output
        .as_ref()
        .filter(|value| !value.is_empty())
        .cloned();

    let capture_mode_from_cli = cli.fullscreen
        || cli.current
        || cli.active_window
        || cli.window_under_cursor
        || cli.transient_only
        || cli.region
        || cli.record.is_some();

    let grab_mode = cli_grab_mode(cli, supported_grab_modes).or_else(|| {
        if start_mode == StartMode::Background {
            Some(GrabMode::AllScreens)
        } else {
            launch_action_grab_mode(
                settings.general.launch_action,
                settings.gui.capture_mode,
                supported_grab_modes,
            )
        }
    });

    if cli.scaled && !cli.fullscreen {
        warnings.push(
            "--scaled is only allowed together with -f/--fullscreen and will be ignored"
                .to_string(),
        );
    }

    let mut video_mode = false;
    let mut recording_mode = None;
    let mut quit_invalid_record = false;
    if let Some(input) = cli.record.as_deref() {
        if let Some(mode) = parse_record_mode(input) {
            recording_mode = Some(mode);
            video_mode = true;
            if start_mode != StartMode::Background {
                include_pointer = settings.gui.video_include_pointer || cli.pointer;
            }
        } else {
            warnings.push(format!("{input} is not a valid mode for --record"));
            quit_invalid_record = true;
        }
    }

    let action = if quit_invalid_record {
        ActionKind::Quit
    } else if start_mode == StartMode::Dbus {
        ActionKind::DbusOnly
    } else if start_mode == StartMode::Background {
        if video_mode {
            ActionKind::RecordVideo
        } else {
            ActionKind::CaptureImage
        }
    } else if cli.launch_only
        || (settings.general.launch_action == LaunchAction::DoNotTakeScreenshot
            && !capture_mode_from_cli)
    {
        ActionKind::OpenDialog
    } else if video_mode {
        ActionKind::RecordVideo
    } else {
        ActionKind::CaptureImage
    };

    ActivationPlan {
        start_mode,
        action,
        video_mode,
        recording_mode,
        grab_mode,
        on_click,
        delay_ms,
        include_pointer,
        include_decorations,
        include_shadow,
        output,
        edit_existing,
        release_capture: cli.release_capture,
        new_instance: cli.new_instance,
        no_notify: cli.no_notify,
        copy_image: cli.copy_image,
        copy_path: cli.copy_path,
        launch_only: cli.launch_only,
        desktop_file: cli.desktop_file.clone(),
        warnings,
        has_cli_options,
    }
}

/// Convenience wrapper that checks `-E` existence on the local filesystem.
pub fn resolve_with_paths(
    cli: &Cli,
    settings: &Settings,
    supported_grab_modes: GrabModeSet,
    supported_shutter_modes: ShutterModes,
) -> ActivationPlan {
    let exists = cli
        .edit_existing
        .as_deref()
        .is_some_and(edit_existing_path_exists);
    resolve(
        cli,
        settings,
        supported_grab_modes,
        supported_shutter_modes,
        exists,
    )
}

/// Auto-export actions for a resolved plan (`SpectacleCore::autoExportActions`).
pub fn export_actions(plan: &ActivationPlan, settings: &Settings) -> ExportAction {
    spectacle_export::auto_export_actions(
        plan.start_mode.into(),
        CliExportOptions {
            output: plan.output.is_some(),
            copy_image: plan.copy_image,
            copy_path: plan.copy_path,
        },
        AutoExportSettings {
            video_mode: plan.video_mode,
            auto_save_image: settings.general.auto_save_image,
            clipboard_group: settings.general.clipboard_group,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectacle_config::{ClipboardGroup, DefaultLocations, KConfigFile};

    fn settings() -> Settings {
        Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        )
    }

    fn cli(f: impl FnOnce(&mut Cli)) -> Cli {
        let mut value = Cli::default();
        f(&mut value);
        value
    }

    fn plan(c: &Cli, s: &Settings) -> ActivationPlan {
        resolve(c, s, GrabModeSet::xcb(2), ShutterModes::BOTH, false)
    }

    fn plan_kwin(c: &Cli, s: &Settings) -> ActivationPlan {
        resolve(c, s, GrabModeSet::kwin(2), ShutterModes::kwin(), false)
    }

    #[test]
    fn default_is_gui_with_launch_action_rectangular_region() {
        let p = plan(&Cli::default(), &settings());
        assert_eq!(p.start_mode, StartMode::Gui);
        assert_eq!(p.action, ActionKind::CaptureImage);
        assert_eq!(p.grab_mode, Some(GrabMode::PerScreenImageNative));
        assert!(!p.video_mode);
        assert!(!p.on_click);
        assert_eq!(p.delay_ms, 0);
        assert!(p.include_decorations && p.include_shadow);
        assert!(!p.include_pointer);
        assert!(!p.has_cli_options);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn start_mode_precedence_matches_spectacle_core() {
        assert_eq!(
            plan(&cli(|c| c.background = true), &settings()).start_mode,
            StartMode::Background
        );
        assert_eq!(
            plan(&cli(|c| c.dbus = true), &settings()).start_mode,
            StartMode::Dbus
        );
        assert_eq!(
            plan(
                &cli(|c| {
                    c.background = true;
                    c.dbus = true;
                }),
                &settings()
            )
            .start_mode,
            StartMode::Background
        );
        assert_eq!(
            plan(
                &cli(|c| {
                    c.gui = true;
                    c.background = true;
                }),
                &settings()
            )
            .start_mode,
            StartMode::Gui
        );
        assert_eq!(
            plan(
                &cli(|c| {
                    c.launch_only = true;
                    c.dbus = true;
                }),
                &settings()
            )
            .start_mode,
            StartMode::Gui
        );
        assert_eq!(
            plan(
                &cli(|c| {
                    c.edit_existing = Some("x.png".into());
                    c.background = true;
                }),
                &settings()
            )
            .start_mode,
            StartMode::Gui
        );
    }

    #[test]
    fn background_ignores_gui_settings_and_uses_cli_defaults() {
        let mut s = settings();
        s.gui.capture_on_click = true;
        s.gui.include_pointer = true;
        s.gui.include_decorations = false;
        s.gui.include_shadow = false;
        let bg = plan(&cli(|c| c.background = true), &s);
        assert!(!bg.on_click);
        assert_eq!(bg.delay_ms, 0);
        assert!(!bg.include_pointer);
        assert!(bg.include_decorations);
        assert!(bg.include_shadow);
        assert_eq!(bg.action, ActionKind::CaptureImage);
        assert_eq!(bg.grab_mode, Some(GrabMode::AllScreens));

        let gui = plan(
            &cli(|c| {
                c.current = true;
            }),
            &s,
        );
        assert!(gui.on_click);
        assert_eq!(gui.delay_ms, -1);
        assert!(gui.include_pointer);
        assert!(!gui.include_decorations);
        assert!(!gui.include_shadow);
        assert_eq!(gui.grab_mode, Some(GrabMode::CurrentScreen));
    }

    #[test]
    fn pointer_decoration_shadow_flags_apply_in_both_modes() {
        let bg = plan(
            &cli(|c| {
                c.background = true;
                c.pointer = true;
                c.no_decoration = true;
                c.no_shadow = true;
            }),
            &settings(),
        );
        assert!(bg.include_pointer);
        assert!(!bg.include_decorations);
        assert!(!bg.include_shadow);
    }

    #[test]
    fn on_click_is_gated_by_supported_shutter_modes() {
        let cli_click = cli(|c| {
            c.background = true;
            c.on_click = true;
            c.delay = Some("1000".into());
        });
        let xcb = plan(&cli_click, &settings());
        assert!(xcb.on_click);
        assert_eq!(xcb.delay_ms, -1);
        let kwin = plan_kwin(&cli_click, &settings());
        assert!(!kwin.on_click);
        assert_eq!(kwin.delay_ms, 1000);
    }

    #[test]
    fn delay_parses_or_falls_back_to_zero() {
        let p = plan(
            &cli(|c| {
                c.background = true;
                c.delay = Some("250".into());
            }),
            &settings(),
        );
        assert_eq!(p.delay_ms, 250);
        let invalid = plan(
            &cli(|c| {
                c.background = true;
                c.delay = Some("abc".into());
            }),
            &settings(),
        );
        assert_eq!(invalid.delay_ms, 0);
    }

    #[test]
    fn capture_mode_flags_follow_fullscreen_current_active_region_under_cursor() {
        let p = plan(
            &cli(|c| {
                c.fullscreen = true;
                c.scaled = true;
            }),
            &settings(),
        );
        assert_eq!(p.grab_mode, Some(GrabMode::AllScreensScaled));
        let p = plan(&cli(|c| c.fullscreen = true), &settings());
        assert_eq!(p.grab_mode, Some(GrabMode::AllScreens));
        let p = plan(&cli(|c| c.active_window = true), &settings());
        assert_eq!(p.grab_mode, Some(GrabMode::ActiveWindow));
        let p = plan(&cli(|c| c.region = true), &settings());
        assert_eq!(p.grab_mode, Some(GrabMode::PerScreenImageNative));
        let p = plan(&cli(|c| c.window_under_cursor = true), &settings());
        assert_eq!(p.grab_mode, Some(GrabMode::TransientWithParent));
        let kwin = plan_kwin(&cli(|c| c.window_under_cursor = true), &settings());
        assert_eq!(kwin.grab_mode, Some(GrabMode::WindowUnderCursor));
    }

    #[test]
    fn cli_mode_priority_fullscreen_then_current_active_region_under_cursor() {
        let p = plan(
            &cli(|c| {
                c.window_under_cursor = true;
                c.region = true;
                c.active_window = true;
                c.current = true;
                c.fullscreen = true;
            }),
            &settings(),
        );
        assert_eq!(p.grab_mode, Some(GrabMode::AllScreens));
        let p = plan(
            &cli(|c| {
                c.window_under_cursor = true;
                c.region = true;
                c.active_window = true;
                c.current = true;
            }),
            &settings(),
        );
        assert_eq!(p.grab_mode, Some(GrabMode::CurrentScreen));
        let p = plan(
            &cli(|c| {
                c.window_under_cursor = true;
                c.region = true;
                c.active_window = true;
            }),
            &settings(),
        );
        assert_eq!(p.grab_mode, Some(GrabMode::ActiveWindow));
        let p = plan(
            &cli(|c| {
                c.window_under_cursor = true;
                c.region = true;
            }),
            &settings(),
        );
        assert_eq!(p.grab_mode, Some(GrabMode::PerScreenImageNative));
    }

    #[test]
    fn scaled_without_fullscreen_warns_and_is_ignored() {
        let p = plan(
            &cli(|c| {
                c.background = true;
                c.scaled = true;
            }),
            &settings(),
        );
        assert!(
            p.warnings
                .iter()
                .any(|w| w.contains("--scaled is only allowed"))
        );
        assert_eq!(p.grab_mode, Some(GrabMode::AllScreens));
    }

    #[test]
    fn record_modes_parse_case_insensitively_and_imply_video() {
        for (input, expected) in [
            ("r", RecordingMode::Region),
            ("R", RecordingMode::Region),
            ("region", RecordingMode::Region),
            ("s", RecordingMode::Screen),
            ("S", RecordingMode::Screen),
            ("screen", RecordingMode::Screen),
            ("w", RecordingMode::Window),
            ("W", RecordingMode::Window),
            ("window", RecordingMode::Window),
        ] {
            let p = plan(
                &cli(|c| {
                    c.background = true;
                    c.record = Some(input.into());
                }),
                &settings(),
            );
            assert_eq!(p.recording_mode, Some(expected), "input {input}");
            assert!(p.video_mode);
            assert_eq!(p.action, ActionKind::RecordVideo);
        }
    }

    #[test]
    fn record_invalid_mode_warns_and_quits_without_recording() {
        let p = plan(
            &cli(|c| {
                c.background = true;
                c.record = Some("z".into());
            }),
            &settings(),
        );
        assert!(
            p.warnings
                .iter()
                .any(|w| w == "z is not a valid mode for --record")
        );
        assert!(p.quit_without_action());
        assert!(p.recording_mode.is_none());
        assert!(!p.video_mode);

        let p = plan(
            &cli(|c| {
                c.background = true;
                c.record = Some(String::new());
            }),
            &settings(),
        );
        assert!(
            p.warnings
                .iter()
                .any(|w| w == " is not a valid mode for --record")
        );
        assert!(p.quit_without_action());
    }

    #[test]
    fn record_in_gui_or_dbus_uses_video_include_pointer_setting() {
        let mut s = settings();
        s.gui.video_include_pointer = false;
        let gui = plan(
            &cli(|c| {
                c.record = Some("screen".into());
            }),
            &s,
        );
        assert_eq!(gui.action, ActionKind::RecordVideo);
        assert!(!gui.include_pointer);
        s.gui.video_include_pointer = true;
        let gui = plan(
            &cli(|c| {
                c.record = Some("screen".into());
            }),
            &s,
        );
        assert!(gui.include_pointer);
        let gui = plan(
            &cli(|c| {
                c.record = Some("screen".into());
                c.pointer = true;
            }),
            &settings(),
        );
        assert!(gui.include_pointer);
        let bg = plan(
            &cli(|c| {
                c.background = true;
                c.record = Some("screen".into());
            }),
            &s,
        );
        assert!(!bg.include_pointer);
    }

    #[test]
    fn edit_existing_existing_file_forces_gui_and_early_action() {
        let p = resolve(
            &cli(|c| {
                c.edit_existing = Some("photo.png".into());
                c.background = true;
                c.record = Some("screen".into());
                c.scaled = true;
            }),
            &settings(),
            GrabModeSet::xcb(2),
            ShutterModes::BOTH,
            true,
        );
        assert_eq!(p.start_mode, StartMode::Gui);
        assert_eq!(p.action, ActionKind::EditExisting);
        assert_eq!(p.edit_existing.as_deref(), Some("photo.png"));
        assert!(!p.video_mode);
        assert!(p.warnings.is_empty());
        assert!(p.grab_mode.is_none());
    }

    #[test]
    fn edit_existing_missing_file_is_ignored_and_normal_flow_continues() {
        let mut s = settings();
        s.general.launch_action = LaunchAction::DoNotTakeScreenshot;
        let p = resolve_with_paths(
            &cli(|c| {
                c.edit_existing = Some("/definitely/not/here.png".into());
                c.background = true;
            }),
            &s,
            GrabModeSet::xcb(2),
            ShutterModes::BOTH,
        );
        // -E forces GUI even when the file does not exist; the normal GUI
        // launch action then applies (DoNotTakeScreenshot opens the dialog).
        assert_eq!(p.start_mode, StartMode::Gui);
        assert_eq!(p.action, ActionKind::OpenDialog);
        assert!(p.edit_existing.is_none());
        assert!(p.has_cli_options);

        let mut default_settings = settings();
        default_settings.general.launch_action = LaunchAction::TakeRectangularScreenshot;
        let p = resolve_with_paths(
            &cli(|c| c.edit_existing = Some("/definitely/not/here.png".into())),
            &default_settings,
            GrabModeSet::xcb(2),
            ShutterModes::BOTH,
        );
        assert_eq!(p.action, ActionKind::CaptureImage);
        assert!(p.edit_existing.is_none());
    }

    #[test]
    fn edit_existing_real_temp_file_is_detected() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("spectacle-cli-test-{}.png", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        let p = resolve_with_paths(
            &cli(|c| c.edit_existing = Some(path.to_string_lossy().into_owned())),
            &settings(),
            GrabModeSet::xcb(2),
            ShutterModes::BOTH,
        );
        assert_eq!(p.action, ActionKind::EditExisting);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn launch_only_and_do_not_take_screenshot_open_dialog_unless_cli_mode() {
        let p = plan(&cli(|c| c.launch_only = true), &settings());
        assert_eq!(p.action, ActionKind::OpenDialog);
        let mut s = settings();
        s.general.launch_action = LaunchAction::DoNotTakeScreenshot;
        let p = plan(&Cli::default(), &s);
        assert_eq!(p.action, ActionKind::OpenDialog);
        let p = plan(&cli(|c| c.fullscreen = true), &s);
        assert_eq!(p.action, ActionKind::CaptureImage);
        let p = plan(
            &cli(|c| {
                c.launch_only = true;
                c.fullscreen = true;
            }),
            &s,
        );
        assert_eq!(p.action, ActionKind::OpenDialog);
    }

    #[test]
    fn launch_action_settings_choose_default_grab_mode() {
        let mut s = settings();
        s.general.launch_action = LaunchAction::TakeFullscreenScreenshot;
        assert_eq!(
            plan(&Cli::default(), &s).grab_mode,
            Some(GrabMode::AllScreens)
        );
        s.general.launch_action = LaunchAction::UseLastUsedCaptureMode;
        s.gui.capture_mode = CaptureMode::ActiveWindow;
        assert_eq!(
            plan(&Cli::default(), &s).grab_mode,
            Some(GrabMode::ActiveWindow)
        );
        s.gui.capture_mode = CaptureMode::CurrentScreen;
        let kwin_single = resolve(
            &Cli::default(),
            &s,
            GrabModeSet::kwin_single_screen(),
            ShutterModes::kwin(),
            false,
        );
        assert_eq!(kwin_single.grab_mode, Some(GrabMode::AllScreens));
    }

    #[test]
    fn dbus_mode_resolves_to_dbus_only_action() {
        let p = plan(&cli(|c| c.dbus = true), &settings());
        assert_eq!(p.start_mode, StartMode::Dbus);
        assert_eq!(p.action, ActionKind::DbusOnly);
        let p = plan(
            &cli(|c| {
                c.dbus = true;
                c.record = Some("r".into());
            }),
            &settings(),
        );
        assert_eq!(p.action, ActionKind::DbusOnly);
        assert!(p.video_mode);
        assert_eq!(p.recording_mode, Some(RecordingMode::Region));
    }

    #[test]
    fn transientonly_alias_warns_and_acts_as_window_under_cursor() {
        let p = plan(
            &cli(|c| {
                c.background = true;
                c.transient_only = true;
            }),
            &settings(),
        );
        assert!(
            p.warnings
                .iter()
                .any(|w| w.contains("--transientonly is deprecated"))
        );
        assert_eq!(p.grab_mode, Some(GrabMode::TransientWithParent));
        assert!(p.has_cli_options);
    }

    #[test]
    fn remaining_flags_are_propagated() {
        let p = plan(
            &cli(|c| {
                c.background = true;
                c.no_notify = true;
                c.output = Some("/tmp/out.png".into());
                c.copy_image = true;
                c.copy_path = true;
                c.new_instance = true;
                c.release_capture = true;
                c.desktop_file = Some("org.example.desktop".into());
            }),
            &settings(),
        );
        assert!(p.no_notify);
        assert_eq!(p.output.as_deref(), Some("/tmp/out.png"));
        assert!(p.copy_image && p.copy_path);
        assert!(p.new_instance);
        assert!(p.release_capture);
        assert_eq!(p.desktop_file.as_deref(), Some("org.example.desktop"));
        assert!(p.has_cli_options);
    }

    #[test]
    fn export_actions_integrate_with_spectacle_export() {
        let p = plan(
            &cli(|c| {
                c.background = true;
                c.output = Some("/tmp/x.png".into());
            }),
            &settings(),
        );
        let actions = export_actions(&p, &settings());
        assert!(actions.contains(ExportAction::SAVE));
        assert!(!actions.contains(ExportAction::COPY_IMAGE));

        let p = plan(
            &cli(|c| {
                c.background = true;
                c.copy_image = true;
            }),
            &settings(),
        );
        let actions = export_actions(&p, &settings());
        assert!(actions.contains(ExportAction::COPY_IMAGE));

        let mut s = settings();
        s.general.auto_save_image = true;
        s.general.clipboard_group = ClipboardGroup::PostScreenshotCopyLocation;
        let p = plan(&Cli::default(), &s);
        let actions = export_actions(&p, &s);
        assert!(actions.contains(ExportAction::SAVE));
        assert!(actions.contains(ExportAction::COPY_PATH));

        let p = plan(
            &cli(|c| {
                c.background = true;
                c.record = Some("r".into());
            }),
            &settings(),
        );
        let actions = export_actions(&p, &settings());
        assert!(actions.contains(ExportAction::SAVE));
        assert!(!actions.contains(ExportAction::COPY_IMAGE));
    }
}
