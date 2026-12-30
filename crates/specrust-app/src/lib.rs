//! Application actor (F8 start): consumes `ActivationPlan` (CLI/D-Bus
//! activation), `IpcEvent` (D-Bus methods/actions/open) and produces the
//! commands the main/window runtime executes (capture, record, open dialog,
//! viewer, quit). Pure Rust, no Qt/IO.
#![forbid(unsafe_code)]

pub mod keepalive;
pub mod launcher;

use std::path::Path;

pub use keepalive::{KeepaliveCounters, KeepaliveKind};
pub use launcher::{LauncherProgress, LauncherTick, LauncherUpdate};

use specrust_capture::orchestration::{GrabModeSet, ShutterModes, resolve_grab_mode};
use specrust_cli::{ActionKind, ActivationPlan, ParsedAction, StartMode, parse_argv, resolve};
use specrust_config::Settings;
use specrust_domain::{CaptureMode, ExportAction, GrabMode, RecordingMode};
use specrust_ipc::{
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
        copy_image: bool,
        copy_path: bool,
        no_notify: bool,
        /// Política resolvida de exportação (Some quando vem de um
        /// `ActivationPlan`; None para atalhos/comandos D-Bus sem CLI).
        export_actions: Option<ExportAction>,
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
    launcher: LauncherProgress,
    keepalive: KeepaliveCounters,
}

impl AppActor {
    pub fn new(grab_modes: GrabModeSet, shutter_modes: ShutterModes) -> Self {
        Self {
            grab_modes,
            shutter_modes,
            recording: None,
            launcher: LauncherProgress::new(),
            keepalive: KeepaliveCounters::new(),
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

    /// SYS-15: delay animation/Unity Launcher state.
    pub fn begin_launcher_delay(&mut self, delay_ms: i64) -> Vec<LauncherUpdate> {
        self.launcher.start(delay_ms)
    }

    pub fn advance_launcher_delay(&mut self, elapsed_ms: i64) -> LauncherTick {
        self.launcher.advance(elapsed_ms)
    }

    pub fn cancel_launcher_delay(&mut self) -> Option<LauncherUpdate> {
        self.launcher.cancel()
    }

    pub fn launcher_progress(&self) -> &LauncherProgress {
        &self.launcher
    }

    /// SYS-22: keepalive counters (notifications/recording/OCR).
    pub fn acquire_keepalive(&mut self, kind: KeepaliveKind) -> u32 {
        self.keepalive.acquire(kind)
    }

    pub fn release_keepalive(&mut self, kind: KeepaliveKind) -> u32 {
        self.keepalive.release(kind)
    }

    pub fn keepalive_counters(&self) -> KeepaliveCounters {
        self.keepalive
    }

    pub fn keepalive_active(&self) -> bool {
        self.keepalive.is_active()
    }

    pub fn active_keepalive_kinds(&self) -> Vec<KeepaliveKind> {
        self.keepalive.active_kinds()
    }

    /// Main loop exit decision: closes after the last window only when no
    /// AppActor/runtime keepalive is held (SYS-22).
    /// Sincroniza o estado quando a gravação é iniciada pela GUI (botão ou
    /// overlay), mantendo atalhos/D-Bus/segunda instância em modo parar.
    pub fn recording_started(&mut self, mode: RecordingMode) {
        if self.recording.is_none() {
            self.keepalive.acquire(KeepaliveKind::Recording);
        }
        self.recording = Some(mode);
    }

    /// Confirma no ator o início real da gravação (após `record::start_recording`
    /// ter sucesso na UI). Até aqui nenhum keepalive é adquirido.
    pub fn confirm_recording_started(&mut self, mode: RecordingMode) {
        self.recording_started(mode);
    }

    /// REC-24/REC-38: o runtime avisou que a gravação terminou (salva,
    /// cancelada ou falhou); libera o keepalive sem gerar comando.
    pub fn recording_finished(&mut self) {
        if self.recording.take().is_some() {
            self.keepalive.release(KeepaliveKind::Recording);
        }
    }

    /// Desfaz qualquer estado/keepalive de gravação após falha ou descarte de
    /// um início de gravação, para a próxima ação não virar `FinishRecording`.
    pub fn rollback_recording_start(&mut self) {
        self.recording_finished();
    }

    pub fn should_exit(
        &self,
        had_window: bool,
        window_count: i32,
        runtime_keepalive: bool,
    ) -> bool {
        had_window && window_count == 0 && !self.keepalive_active() && !runtime_keepalive
    }

    /// `SpectacleCore::activate(arguments, workingDirectory)`.
    pub fn handle_activation_args(
        &mut self,
        arguments: &[String],
        working_directory: &str,
        settings: &Settings,
    ) -> Result<Vec<AppCommand>, AppError> {
        let bin = arguments.first().map(String::as_str).unwrap_or("specrust");
        // `--quit` explícito (fora do parser CLI atual) encerra a instância.
        if arguments.len() == 2 && arguments[1] == "--quit" {
            return Ok(vec![AppCommand::Quit]);
        }
        let invocation = parse_argv(arguments)
            .map_err(|error| AppError::Parse(error.message(bin).trim().to_string()))?;
        match invocation.action {
            ParsedAction::Help => Ok(vec![AppCommand::PrintAndQuit {
                text: specrust_cli::render_help(&invocation.bin),
            }]),
            ParsedAction::HelpAll => Ok(vec![AppCommand::PrintAndQuit {
                text: specrust_cli::render_help_all(&invocation.bin),
            }]),
            ParsedAction::Version => Ok(vec![AppCommand::PrintAndQuit {
                text: specrust_cli::version_text(),
            }]),
            ParsedAction::Author => Ok(vec![AppCommand::PrintAndQuit {
                text: specrust_cli::author_text(),
            }]),
            ParsedAction::License => Ok(vec![AppCommand::PrintAndQuit {
                text: specrust_cli::license_text().to_string(),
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
            self.keepalive.release(KeepaliveKind::Recording);
            return vec![AppCommand::FinishRecording];
        }
        match plan.action {
            ActionKind::Quit => {
                if activation_should_quit(&plan) {
                    vec![AppCommand::Quit]
                } else {
                    eprintln!("specrust: ativação inválida ignorada (sem encerrar a primária)");
                    Vec::new()
                }
            }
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
                let actions = specrust_cli::export_actions(&plan, settings);
                vec![AppCommand::Capture {
                    grab_mode,
                    delay_ms: plan.delay_ms,
                    include_pointer: plan.include_pointer,
                    include_decorations: plan.include_decorations,
                    include_shadow: plan.include_shadow,
                    start_mode: plan.start_mode,
                    release_capture: plan.release_capture,
                    output: plan.output,
                    copy_image: plan.copy_image,
                    copy_path: plan.copy_path,
                    no_notify: plan.no_notify,
                    export_actions: Some(actions),
                }]
            }
            ActionKind::RecordVideo => {
                let Some(mode) = plan.recording_mode else {
                    eprintln!("specrust: modo de gravação inválido");
                    return Vec::new();
                };
                // O estado de gravação/keepalive só é confirmado após a UI
                // iniciar a gravação com sucesso (`confirm_recording_started`).
                vec![AppCommand::StartRecording {
                    mode,
                    include_pointer: settings.gui.video_include_pointer,
                    output: plan.output,
                }]
            }
        }
    }

    /// Consume one `org.specrust.SpecRust` / KDBusService / Application event.
    pub fn handle_ipc_event(&mut self, event: IpcEvent, settings: &Settings) -> Vec<AppCommand> {
        match event {
            IpcEvent::Command(command) => self.handle_dbus_command(command, settings),
            IpcEvent::Activation(request) => self
                .handle_activation_args(&request.arguments, &request.working_directory, settings)
                .unwrap_or_else(|error| {
                    eprintln!("specrust: ativação inválida ignorada: {error}");
                    Vec::new()
                }),
            IpcEvent::OpenRequest(request) => vec![AppCommand::OpenUris { uris: request.uris }],
            IpcEvent::Action(request) => self.handle_action(&request.action_name, settings),
        }
    }

    pub fn drain_queue(
        &mut self,
        queue: &specrust_ipc::EventQueue,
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
                self.keepalive.release(KeepaliveKind::Recording);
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
                    copy_image: false,
                    copy_path: false,
                    no_notify: false,
                    export_actions: None,
                }]
            }
            ShortcutEffect::Record(mode) => vec![AppCommand::StartRecording {
                mode,
                include_pointer: settings.gui.video_include_pointer,
                output: None,
            }],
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
                copy_image: false,
                copy_path: false,
                no_notify: false,
                export_actions: None,
            }],
            ResolvedCommand::Record {
                mode,
                include_pointer,
            } => {
                if self.recording.is_some() {
                    return Vec::new();
                }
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

/// `--quit` explícito encerra o app; `-R <modo inválido>` é mapeado a
/// `ActionKind::Quit` pelo resolvedor CLI com um aviso, mas não deve derrubar
/// a instância primária recebendo a ativação por D-Bus.
pub fn activation_should_quit(plan: &ActivationPlan) -> bool {
    plan.action == ActionKind::Quit
        && !plan
            .warnings
            .iter()
            .any(|warning| warning.contains("is not a valid mode for --record"))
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
    use specrust_config::{DefaultLocations, KConfigFile};
    use specrust_domain::RecordingMode;
    use specrust_ipc::{ActivationRequest, OpenRequest};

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
            .handle_activation_args(&["specrust".into(), "-f".into(), "-p".into()], "/tmp", &s)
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
            .handle_activation_args(&["specrust".into(), "--help".into()], "/tmp", &s)
            .unwrap();
        assert!(
            matches!(&help[0], AppCommand::PrintAndQuit { text } if text.starts_with("Usage: specrust"))
        );
        assert!(
            actor
                .handle_activation_args(&["specrust".into(), "--bogus".into()], "/tmp", &s)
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
        assert!(!actor.is_recording());
        actor.confirm_recording_started(RecordingMode::Screen);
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
    fn gui_recording_started_syncs_actions_and_keepalive() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        actor.recording_started(RecordingMode::Region);
        assert!(actor.is_recording());
        assert_eq!(actor.recording_mode(), Some(RecordingMode::Region));
        assert!(
            actor
                .active_keepalive_kinds()
                .contains(&KeepaliveKind::Recording)
        );
        assert_eq!(
            actor.handle_action("RecordScreen", &s),
            vec![AppCommand::FinishRecording]
        );
        assert!(!actor.is_recording());
        actor.recording_finished();
        assert!(!actor.is_recording());
        assert!(
            !actor
                .active_keepalive_kinds()
                .contains(&KeepaliveKind::Recording)
        );
    }

    #[test]
    fn dbus_commands_map_to_commands_with_resolved_settings() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let capture = actor.handle_ipc_event(
            IpcEvent::Command(DbusCommand::ActiveWindow {
                include_decorations: specrust_ipc::TriBool::UseSetting,
                include_pointer: specrust_ipc::TriBool::UseSetting,
                include_shadow: specrust_ipc::TriBool::False,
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
                include_pointer: specrust_ipc::TriBool::UseSetting,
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
        actor.confirm_recording_started(RecordingMode::Region);
        // Segunda gravação via D-Bus é no-op (isRecording).
        assert!(
            actor
                .handle_ipc_event(
                    IpcEvent::Command(DbusCommand::RecordWindow {
                        include_pointer: specrust_ipc::TriBool::True,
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
        actor.confirm_recording_started(RecordingMode::Region);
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
    fn activation_background_copy_flags_reach_capture_command() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let commands = actor
            .handle_activation_args(
                &[
                    "specrust".into(),
                    "--background".into(),
                    "-f".into(),
                    "-c".into(),
                ],
                "/tmp",
                &s,
            )
            .unwrap();
        let invocation = specrust_cli::parse_argv(&[
            "specrust".into(),
            "--background".into(),
            "-f".into(),
            "-c".into(),
        ])
        .unwrap();
        let ParsedAction::Run(cli) = invocation.action else {
            panic!("expected Run invocation");
        };
        let plan =
            specrust_cli::resolve_with_paths(&cli, &s, actor.grab_modes, actor.shutter_modes);
        let expected = specrust_cli::export_actions(&plan, &s);
        assert_eq!(expected, ExportAction::COPY_IMAGE);
        assert!(
            matches!(
                commands.as_slice(),
                [AppCommand::Capture {
                    start_mode: StartMode::Background,
                    copy_image: true,
                    copy_path: false,
                    no_notify: false,
                    export_actions: Some(actions),
                    ..
                }] if *actions == expected
            ),
            "unexpected {commands:?}"
        );

        let commands = actor
            .handle_activation_args(
                &[
                    "specrust".into(),
                    "--background".into(),
                    "-f".into(),
                    "--copy-path".into(),
                    "-n".into(),
                ],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(
            matches!(
                commands.as_slice(),
                [AppCommand::Capture {
                    start_mode: StartMode::Background,
                    copy_image: false,
                    copy_path: true,
                    no_notify: true,
                    export_actions: Some(actions),
                    ..
                }] if *actions == (ExportAction::SAVE | ExportAction::COPY_PATH)
            ),
            "unexpected {commands:?}"
        );
    }

    #[test]
    fn activation_forwarded_command_line_uses_cli_plan() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let commands = actor.handle_ipc_event(
            IpcEvent::Activation(ActivationRequest {
                arguments: vec!["specrust".into(), "-m".into(), "-p".into()],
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
        let queue = specrust_ipc::EventQueue::new();
        queue.push(IpcEvent::OpenRequest(OpenRequest {
            uris: vec!["file:///tmp/a.png".into()],
            platform_data: Default::default(),
        }));
        queue.push(IpcEvent::Action(specrust_ipc::ActionRequest {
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
    fn actor_recording_keepalive_tracks_start_and_finish() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        assert!(!actor.keepalive_active());
        let start = actor
            .handle_activation_args(
                &["specrust".into(), "-R".into(), "screen".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(matches!(
            start.as_slice(),
            [AppCommand::StartRecording { .. }]
        ));
        assert!(!actor.keepalive_active());
        actor.confirm_recording_started(RecordingMode::Screen);
        assert!(actor.keepalive_active());
        assert_eq!(
            actor.keepalive_counters().count(KeepaliveKind::Recording),
            1
        );
        assert_eq!(
            actor.active_keepalive_kinds(),
            vec![KeepaliveKind::Recording]
        );
        // Any activation while recording finishes it and releases the keepalive.
        let finish = actor
            .handle_activation_args(&["specrust".into(), "-f".into()], "/tmp", &s)
            .unwrap();
        assert_eq!(finish, vec![AppCommand::FinishRecording]);
        assert!(!actor.keepalive_active());
        assert_eq!(
            actor.keepalive_counters().count(KeepaliveKind::Recording),
            0
        );
        // Notification/OCR counters coexist and are released independently.
        actor.acquire_keepalive(KeepaliveKind::Notification);
        actor.acquire_keepalive(KeepaliveKind::Ocr);
        actor.acquire_keepalive(KeepaliveKind::Ocr);
        assert_eq!(actor.keepalive_counters().total(), 3);
        actor.release_keepalive(KeepaliveKind::Notification);
        actor.release_keepalive(KeepaliveKind::Ocr);
        assert!(actor.keepalive_active());
        actor.release_keepalive(KeepaliveKind::Ocr);
        assert!(!actor.keepalive_active());
    }

    #[test]
    fn should_exit_respects_recording_notification_ocr_and_runtime_keepalive() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        assert!(!actor.should_exit(false, 0, false));
        assert!(actor.should_exit(true, 0, false));
        assert!(!actor.should_exit(true, 1, false));
        assert!(!actor.should_exit(true, 0, true));

        let _ = actor
            .handle_activation_args(
                &["specrust".into(), "-R".into(), "screen".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        actor.confirm_recording_started(RecordingMode::Screen);
        assert!(!actor.should_exit(true, 0, false));
        let _ = actor
            .handle_activation_args(&["specrust".into(), "-f".into()], "/tmp", &s)
            .unwrap();
        assert!(actor.should_exit(true, 0, false));

        actor.acquire_keepalive(KeepaliveKind::Notification);
        assert!(!actor.should_exit(true, 0, false));
        actor.release_keepalive(KeepaliveKind::Notification);
        actor.acquire_keepalive(KeepaliveKind::Ocr);
        assert!(!actor.should_exit(true, 0, false));
        actor.release_keepalive(KeepaliveKind::Ocr);
        assert!(actor.should_exit(true, 0, false));
    }

    #[test]
    fn actor_launcher_delay_emits_unity_progress_sequence() {
        let mut actor = AppActor::with_common_capabilities();
        assert_eq!(actor.begin_launcher_delay(0), Vec::new());
        assert_eq!(
            actor.begin_launcher_delay(400),
            vec![LauncherUpdate::Started, LauncherUpdate::Progress(0.0)]
        );
        let mid = actor.advance_launcher_delay(100);
        assert_eq!(mid.updates, vec![LauncherUpdate::Progress(0.25)]);
        assert!(!mid.finished);
        let done = actor.advance_launcher_delay(400);
        assert_eq!(
            done.updates,
            vec![LauncherUpdate::Progress(1.0), LauncherUpdate::Stopped]
        );
        assert!(done.finished);
        assert!(!actor.launcher_progress().is_running());

        let _ = actor.begin_launcher_delay(500);
        let _ = actor.advance_launcher_delay(50);
        assert_eq!(actor.cancel_launcher_delay(), Some(LauncherUpdate::Stopped));
        assert_eq!(actor.cancel_launcher_delay(), None);
    }

    #[test]
    fn recording_finished_clears_state_and_keepalive() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let commands = actor
            .handle_activation_args(
                &["specrust".into(), "-R".into(), "screen".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(matches!(
            commands.as_slice(),
            [AppCommand::StartRecording { .. }]
        ));
        actor.confirm_recording_started(RecordingMode::Screen);
        assert!(actor.is_recording());
        assert!(actor.keepalive_active());
        actor.recording_finished();
        assert!(!actor.is_recording());
        assert!(actor.recording_mode().is_none());
        assert!(!actor.keepalive_active());
        actor.recording_finished();
        assert!(!actor.is_recording());
    }

    #[test]
    fn activation_record_video_and_edit_existing() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let record = actor
            .handle_activation_args(
                &["specrust".into(), "-R".into(), "screen".into()],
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
        actor.confirm_recording_started(RecordingMode::Screen);
        actor.handle_action("FullScreenScreenShot", &s);
        let dir = std::env::temp_dir();
        let path = dir.join("specrust-app-existing.png");
        std::fs::write(&path, b"x").unwrap();
        let edit = actor
            .handle_activation_args(
                &[
                    "specrust".into(),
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
        let invalid = actor
            .handle_activation_args(
                &["specrust".into(), "-R".into(), "invalid".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(invalid.is_empty());
    }

    #[test]
    fn invalid_activation_never_quits_primary_but_explicit_quit_still_does() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        for args in [
            vec!["specrust".into(), "--bogus".into()],
            vec!["specrust".into(), "-R".into(), "invalid".into()],
        ] {
            let commands = actor.handle_ipc_event(
                IpcEvent::Activation(ActivationRequest {
                    arguments: args.clone(),
                    working_directory: "/tmp".into(),
                    platform_data: Default::default(),
                }),
                &s,
            );
            assert!(
                !commands.contains(&AppCommand::Quit),
                "{args:?} não deve encerrar a primária: {commands:?}"
            );
            assert!(commands.is_empty(), "{args:?} => {commands:?}");
        }
        let quit = actor.handle_ipc_event(
            IpcEvent::Activation(ActivationRequest {
                arguments: vec!["specrust".into(), "--quit".into()],
                working_directory: "/tmp".into(),
                platform_data: Default::default(),
            }),
            &s,
        );
        assert_eq!(quit, vec![AppCommand::Quit]);
    }

    #[test]
    fn failed_recording_start_rolls_back_state_and_keepalive() {
        let s = settings();
        let mut actor = AppActor::with_common_capabilities();
        let start = actor
            .handle_activation_args(
                &["specrust".into(), "-R".into(), "screen".into()],
                "/tmp",
                &s,
            )
            .unwrap();
        assert!(matches!(
            start.as_slice(),
            [AppCommand::StartRecording { .. }]
        ));
        // Sem confirmação da UI não há estado nem keepalive presos.
        assert!(!actor.is_recording());
        assert!(!actor.keepalive_active());
        assert_eq!(actor.active_keepalive_kinds(), Vec::<KeepaliveKind>::new());
        // Próxima ação após falha inicia captura normalmente, não FinishRecording.
        let next = actor.handle_action("FullScreenScreenShot", &s);
        assert!(matches!(next.as_slice(), [AppCommand::Capture { .. }]));

        // Com gravação confirmada, rollback explícito limpa estado/keepalive.
        actor.confirm_recording_started(RecordingMode::Screen);
        assert!(actor.keepalive_active());
        assert_eq!(
            actor.handle_action("RecordScreen", &s),
            vec![AppCommand::FinishRecording]
        );
        actor.rollback_recording_start();
        assert!(!actor.is_recording());
        assert!(!actor.keepalive_active());
        let after_rollback = actor.handle_action("RecordRegion", &s);
        assert!(matches!(
            after_rollback.as_slice(),
            [AppCommand::StartRecording {
                mode: RecordingMode::Region,
                ..
            }]
        ));
    }
}
