//! Application actor (F8 start): consumes `ActivationPlan` (CLI/D-Bus
//! activation), `IpcEvent` (D-Bus methods/actions/open) and produces the
//! commands the main/window runtime executes (capture, record, open dialog,
//! viewer, quit). Pure Rust, no Qt/IO.
#![forbid(unsafe_code)]

use std::path::Path;

use spectacle_capture::orchestration::{GrabModeSet, ShutterModes, resolve_grab_mode};
use spectacle_cli::{ActionKind, ActivationPlan, ParsedAction, StartMode, parse_argv, resolve};
use spectacle_config::Settings;
use spectacle_domain::{CaptureMode, GrabMode, RecordingMode};
use spectacle_ipc::{
    DbusCommand, IpcEvent, ResolvedCommand, ShortcutEffect, effect_for_action_name,
    parse_key_sequence_list,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppCommand {
    Capture {
        grab_mode: GrabMode,
        delay_ms: i64,
        include_pointer: bool,
        include_decorations: bool,
        include_shadow: bool,
        start_mode: StartMode,
        release_capture: bool,
        output: Option<String>,
    },
    StartRecording {
        mode: RecordingMode,
        include_pointer: bool,
        output: Option<String>,
    },
    FinishRecording,
    OpenDialog {
        start_mode: StartMode,
    },
    EditExisting {
        path: String,
        start_mode: StartMode,
    },
    OpenUris {
        uris: Vec<String>,
    },
    PrintAndQuit {
        text: String,
    },
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    #[error("invalid activation arguments: {0}")]
    Parse(String),
}

pub struct AppActor {
    grab_modes: GrabModeSet,
    shutter_modes: ShutterModes,
    recording: Option<RecordingMode>,
}

impl AppActor {
    pub fn new(grab_modes: GrabModeSet, shutter_modes: ShutterModes) -> Self {
        Self {
            grab_modes,
            shutter_modes,
            recording: None,
        }
    }

    pub fn with_common_capabilities() -> Self {
        Self::new(GrabModeSet::xcb(2), ShutterModes::BOTH)
    }

    pub fn recording_mode(&self) -> Option<RecordingMode> {
        self.recording
    }

    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// `SpectacleCore::activate(arguments, workingDirectory)`.
    pub fn handle_activation_args(
        &mut self,
        arguments: &[String],
        working_directory: &str,
        settings: &Settings,
    ) -> Result<Vec<AppCommand>, AppError> {
        let bin = arguments.first().map(String::as_str).unwrap_or("spectacle");
        let invocation = parse_argv(arguments)
            .map_err(|error| AppError::Parse(error.message(bin).trim().to_string()))?;
        match invocation.action {
            ParsedAction::Help => Ok(vec![AppCommand::PrintAndQuit {
                text: spectacle_cli::render_help(&invocation.bin),
            }]),
            ParsedAction::HelpAll => Ok(vec![AppCommand::PrintAndQuit {
                text: spectacle_cli::render_help_all(&invocation.bin),
            }]),
            ParsedAction::Version => Ok(vec![AppCommand::PrintAndQuit {
                text: spectacle_cli::version_text(),
            }]),
            ParsedAction::Author => Ok(vec![AppCommand::PrintAndQuit {
                text: spectacle_cli::author_text(),
            }]),
            ParsedAction::License => Ok(vec![AppCommand::PrintAndQuit {
                text: spectacle_cli::license_text().to_string(),
            }]),
            ParsedAction::Run(cli) => {
                let edit_path = cli.edit_existing.as_deref().map(|value| {
                    let relative = value.strip_prefix("file://").unwrap_or(value);
                    let path = Path::new(relative);
                    if path.is_absolute() {
                        path.to_path_buf()
                    } else {
                        Path::new(working_directory).join(path)
                    }
                });
                let exists = edit_path.as_deref().is_some_and(Path::exists);
                let plan = resolve(&cli, settings, self.grab_modes, self.shutter_modes, exists);
                let mut commands = self.handle_plan(plan, settings);
                if let Some(path) = edit_path
                    && let Some(AppCommand::EditExisting { path: out, .. }) = commands.first_mut()
                {
                    *out = path.to_string_lossy().to_string();
                }
                Ok(commands)
            }
        }
    }

    /// `SpectacleCore::activate` after CLI resolution.
    pub fn handle_plan(&mut self, plan: ActivationPlan, settings: &Settings) -> Vec<AppCommand> {
        if self.recording.is_some() {
            self.recording = None;
            return vec![AppCommand::FinishRecording];
        }
        match plan.action {
            ActionKind::Quit => vec![AppCommand::Quit],
            ActionKind::EditExisting => vec![AppCommand::EditExisting {
                path: plan.edit_existing.unwrap_or_default(),
                start_mode: StartMode::Gui,
            }],
            ActionKind::OpenDialog => vec![AppCommand::OpenDialog {
                start_mode: plan.start_mode,
            }],
            ActionKind::DbusOnly => Vec::new(),
            ActionKind::CaptureImage => {
                let Some(grab_mode) = plan.grab_mode else {
                    return vec![AppCommand::OpenDialog {
                        start_mode: plan.start_mode,
                    }];
                };
                vec![AppCommand::Capture {
                    grab_mode,
                    delay_ms: plan.delay_ms,
                    include_pointer: plan.include_pointer,
                    include_decorations: plan.include_decorations,
                    include_shadow: plan.include_shadow,
                    start_mode: plan.start_mode,
                    release_capture: plan.release_capture,
                    output: plan.output,
                }]
            }
            ActionKind::RecordVideo => {
                let Some(mode) = plan.recording_mode else {
                    return vec![AppCommand::Quit];
                };
                self.recording = Some(mode);
                vec![AppCommand::StartRecording {
                    mode,
                    include_pointer: settings.gui.video_include_pointer,
                    output: plan.output,
                }]
            }
        }
    }

    /// Consume one `org.kde.Spectacle` / KDBusService / Application event.
    pub fn handle_ipc_event(&mut self, event: IpcEvent, settings: &Settings) -> Vec<AppCommand> {
        match event {
            IpcEvent::Command(command) => self.handle_dbus_command(command, settings),
            IpcEvent::Activation(request) => self
                .handle_activation_args(&request.arguments, &request.working_directory, settings)
                .unwrap_or_else(|error| {
                    eprintln!("spectacle: {error}");
                    vec![AppCommand::Quit]
                }),
            IpcEvent::OpenRequest(request) => vec![AppCommand::OpenUris { uris: request.uris }],
            IpcEvent::Action(request) => self.handle_action(&request.action_name, settings),
        }
    }

    pub fn drain_queue(
        &mut self,
        queue: &spectacle_ipc::EventQueue,
        settings: &Settings,
    ) -> Vec<AppCommand> {
        let mut out = Vec::new();
        for event in queue.drain() {
            out.extend(self.handle_ipc_event(event, settings));
        }
        out
    }

    /// `SpectacleCore::activateAction` for global shortcuts/desktop actions.
    pub fn handle_action(&mut self, action_name: &str, settings: &Settings) -> Vec<AppCommand> {
        let effect = effect_for_action_name(action_name, self.recording.is_some(), self.recording);
        match effect {
            ShortcutEffect::FinishRecording => {
                self.recording = None;
                vec![AppCommand::FinishRecording]
            }
            ShortcutEffect::Capture(mode) => {
                let grab_mode = capture_grab_mode(mode, self.grab_modes);
                vec![AppCommand::Capture {
                    grab_mode,
                    delay_ms: 0,
                    include_pointer: settings.gui.include_pointer,
                    include_decorations: settings.gui.include_decorations,
                    include_shadow: settings.gui.include_shadow,
                    start_mode: StartMode::Dbus,
                    release_capture: false,
                    output: None,
                }]
            }
            ShortcutEffect::Record(mode) => {
                self.recording = Some(mode);
                vec![AppCommand::StartRecording {
                    mode,
                    include_pointer: settings.gui.video_include_pointer,
                    output: None,
                }]
            }
            ShortcutEffect::OpenWithoutScreenshot => vec![AppCommand::OpenDialog {
                start_mode: StartMode::Gui,
            }],
            ShortcutEffect::None => Vec::new(),
        }
    }

    fn handle_dbus_command(
        &mut self,
        command: DbusCommand,
        settings: &Settings,
    ) -> Vec<AppCommand> {
        match command.resolve(settings) {
            ResolvedCommand::Capture {
                mode,
                include_pointer,
                include_decorations,
                include_shadow,
            } => vec![AppCommand::Capture {
                grab_mode: capture_grab_mode(mode, self.grab_modes),
                delay_ms: 0,
                include_pointer,
                include_decorations,
                include_shadow,
                start_mode: StartMode::Dbus,
                release_capture: false,
                output: None,
            }],
            ResolvedCommand::Record {
                mode,
                include_pointer,
            } => {
                if self.recording.is_some() {
                    return Vec::new();
                }
                self.recording = Some(mode);
                vec![AppCommand::StartRecording {
                    mode,
                    include_pointer,
                    output: None,
                }]
            }
            ResolvedCommand::OpenWithoutScreenshot => vec![AppCommand::OpenDialog {
                start_mode: StartMode::Gui,
            }],
        }
    }
}

fn capture_grab_mode(mode: CaptureMode, grab_modes: GrabModeSet) -> GrabMode {
    match mode {
        CaptureMode::RectangularRegion => GrabMode::PerScreenImageNative,
        CaptureMode::AllScreens => GrabMode::AllScreens,
        CaptureMode::AllScreensScaled => GrabMode::AllScreensScaled,
        CaptureMode::CurrentScreen => GrabMode::CurrentScreen,
        CaptureMode::ActiveWindow => GrabMode::ActiveWindow,
        CaptureMode::WindowUnderCursor => {
            resolve_grab_mode(CaptureMode::WindowUnderCursor, grab_modes)
                .unwrap_or(GrabMode::WindowUnderCursor)
        }
        CaptureMode::FullScreen => GrabMode::AllScreens,
    }
}

/// Helper for tests/tools: check whether a shortcut text is valid syntax.
pub fn valid_shortcut_text(text: &str) -> bool {
    parse_key_sequence_list(text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectacle_config::{DefaultLocations, KConfigFile};
    use spectacle_domain::RecordingMode;
    use spectacle_ipc::{ActivationRequest, OpenRequest};

    fn settings() -> Settings {
        let mut settings = Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        );
        settings.gui.include_pointer = true;
        settings.gui.include_decorations = false;
        settings.gui.include_shadow = true;
        settings.gui.video_include_pointer = false;
        settings
    }

    #[test]
    fn activation_args_capture_and_help() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let commands = actor
            .handle_activation_args(&["spectacle".into(), "-f".into(), "-p".into()], "/tmp", &s)
            .unwrap();
        assert_eq!(commands.len(), 1);
        match &commands[0] {
            AppCommand::Capture {
                grab_mode,
                include_pointer,
                include_decorations,
                include_shadow,
                start_mode,
                ..
            } => {
                assert_eq!(*grab_mode, GrabMode::AllScreens);
                assert!(*include_pointer);
                assert!(!*include_decorations);
                assert!(*include_shadow);
                assert_eq!(*start_mode, StartMode::Gui);
            }
            other => panic!("unexpected {other:?}"),
        }
        let help = actor
            .handle_activation_args(&["spectacle".into(), "--help".into()], "/tmp", &s)
            .unwrap();
        assert!(
            matches!(&help[0], AppCommand::PrintAndQuit { text } if text.starts_with("Usage: spectacle"))
        );
        assert!(
            actor
                .handle_activation_args(&["spectacle".into(), "--bogus".into()], "/tmp", &s)
                .is_err()
        );
    }

    #[test]
    fn activation_while_recording_finishes_recording() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let started = actor.handle_action("RecordScreen", &s);
        assert!(matches!(
            started.as_slice(),
            [AppCommand::StartRecording {
                mode: RecordingMode::Screen,
                ..
            }]
        ));
        assert!(actor.is_recording());
        let plan = ActivationPlan {
            start_mode: StartMode::Dbus,
            action: ActionKind::CaptureImage,
            video_mode: false,
            recording_mode: None,
            grab_mode: Some(GrabMode::AllScreens),
            on_click: false,
            delay_ms: 0,
            include_pointer: false,
            include_decorations: false,
            include_shadow: false,
            output: None,
            edit_existing: None,
            release_capture: false,
            new_instance: false,
            no_notify: false,
            copy_image: false,
            copy_path: false,
            launch_only: false,
            desktop_file: None,
            warnings: Vec::new(),
            has_cli_options: false,
        };
        assert_eq!(
            actor.handle_plan(plan, &s),
            vec![AppCommand::FinishRecording]
        );
        assert!(!actor.is_recording());
    }

    #[test]
    fn dbus_commands_map_to_commands_with_resolved_settings() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let capture = actor.handle_ipc_event(
            IpcEvent::Command(DbusCommand::ActiveWindow {
                include_decorations: spectacle_ipc::TriBool::UseSetting,
                include_pointer: spectacle_ipc::TriBool::UseSetting,
                include_shadow: spectacle_ipc::TriBool::False,
            }),
            &s,
        );
        assert!(matches!(
            capture.as_slice(),
            [AppCommand::Capture {
                grab_mode: GrabMode::ActiveWindow,
                include_decorations: false,
                include_pointer: true,
                include_shadow: false,
                start_mode: StartMode::Dbus,
                ..
            }]
        ));
        let record = actor.handle_ipc_event(
            IpcEvent::Command(DbusCommand::RecordRegion {
                include_pointer: spectacle_ipc::TriBool::UseSetting,
            }),
            &s,
        );
        assert_eq!(
            record,
            vec![AppCommand::StartRecording {
                mode: RecordingMode::Region,
                include_pointer: false,
                output: None,
            }]
        );
        // Segunda gravação via D-Bus é no-op (isRecording).
        assert!(
            actor
                .handle_ipc_event(
                    IpcEvent::Command(DbusCommand::RecordWindow {
                        include_pointer: spectacle_ipc::TriBool::True,
                    }),
                    &s,
                )
                .is_empty()
        );
    }

    #[test]
    fn start_agent_and_open_without_screenshot_open_dialog() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        assert_eq!(
            actor.handle_ipc_event(IpcEvent::Command(DbusCommand::StartAgent), &s),
            vec![AppCommand::OpenDialog {
                start_mode: StartMode::Gui
            }]
        );
        assert_eq!(
            actor.handle_ipc_event(IpcEvent::Command(DbusCommand::OpenWithoutScreenshot), &s),
            vec![AppCommand::OpenDialog {
                start_mode: StartMode::Gui
            }]
        );
    }

    #[test]
    fn action_shortcuts_capture_record_and_toggle() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let full = actor.handle_action("FullScreenScreenShot", &s);
        assert!(matches!(
            &full[0],
            AppCommand::Capture {
                grab_mode: GrabMode::AllScreens,
                start_mode: StartMode::Dbus,
                ..
            }
        ));
        let region = actor.handle_action("RectangularRegionScreenShot", &s);
        assert!(matches!(
            &region[0],
            AppCommand::Capture {
                grab_mode: GrabMode::PerScreenImageNative,
                ..
            }
        ));
        let record = actor.handle_action("RecordRegion", &s);
        assert_eq!(
            record,
            vec![AppCommand::StartRecording {
                mode: RecordingMode::Region,
                include_pointer: false,
                output: None,
            }]
        );
        // Qualquer ação finaliza a gravação ativa.
        assert_eq!(
            actor.handle_action("FullScreenScreenShot", &s),
            vec![AppCommand::FinishRecording]
        );
        assert!(!actor.is_recording());
        assert_eq!(
            actor.handle_action("OpenWithoutScreenshot", &s),
            vec![AppCommand::OpenDialog {
                start_mode: StartMode::Gui
            }]
        );
        assert!(actor.handle_action("_launch", &s).is_empty());
    }

    #[test]
    fn activation_forwarded_command_line_uses_cli_plan() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let commands = actor.handle_ipc_event(
            IpcEvent::Activation(ActivationRequest {
                arguments: vec!["spectacle".into(), "-m".into(), "-p".into()],
                working_directory: "/tmp".into(),
                platform_data: Default::default(),
            }),
            &s,
        );
        assert!(matches!(
            commands.as_slice(),
            [AppCommand::Capture {
                grab_mode: GrabMode::CurrentScreen,
                include_pointer: true,
                ..
            }]
        ));
    }

    #[test]
    fn open_request_and_queue_drain_preserve_order() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let queue = spectacle_ipc::EventQueue::new();
        queue.push(IpcEvent::OpenRequest(OpenRequest {
            uris: vec!["file:///tmp/a.png".into()],
            platform_data: Default::default(),
        }));
        queue.push(IpcEvent::Action(spectacle_ipc::ActionRequest {
            action_name: "RecordWindow".into(),
            parameter: Vec::new(),
            platform_data: Default::default(),
        }));
        queue.push(IpcEvent::Command(DbusCommand::OpenWithoutScreenshot));
        let commands = actor.drain_queue(&queue, &s);
        assert_eq!(commands.len(), 3);
        assert_eq!(
            commands[0],
            AppCommand::OpenUris {
                uris: vec!["file:///tmp/a.png".into()]
            }
        );
        assert_eq!(
            commands[1],
            AppCommand::StartRecording {
                mode: RecordingMode::Window,
                include_pointer: false,
                output: None,
            }
        );
        assert_eq!(
            commands[2],
            AppCommand::OpenDialog {
                start_mode: StartMode::Gui
            }
        );
        assert!(queue.is_empty());
        assert!(valid_shortcut_text("Meta+Shift+R"));
        assert!(!valid_shortcut_text("Meta+Nope"));
    }

    #[test]
    fn activation_record_video_and_edit_existing() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let record = actor
            .handle_activation_args(
                &["spectacle".into(), "-R".into(), "screen".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(matches!(
            record.as_slice(),
            [AppCommand::StartRecording {
                mode: RecordingMode::Screen,
                ..
            }]
        ));
        actor.handle_action("FullScreenScreenShot", &s);
        let dir = std::env::temp_dir();
        let path = dir.join("spectacle-app-existing.png");
        std::fs::write(&path, b"x").unwrap();
        let edit = actor
            .handle_activation_args(
                &[
                    "spectacle".into(),
                    "-i".into(),
                    "-E".into(),
                    path.to_string_lossy().to_string(),
                ],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(matches!(
            edit.as_slice(),
            [AppCommand::EditExisting { path: out, .. }] if out == &path.to_string_lossy()
        ));
        let _ = std::fs::remove_file(path);
        let quit = actor
            .handle_activation_args(
                &["spectacle".into(), "-R".into(), "invalid".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        assert_eq!(quit, vec![AppCommand::Quit]);
    }
}
