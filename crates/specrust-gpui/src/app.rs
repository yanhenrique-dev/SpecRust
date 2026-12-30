//! UI GPUI 0.3 do app SpecRust.
#![allow(clippy::too_many_arguments)]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, ClickEvent, Context, FontWeight, ImageSource,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, PathBuilder,
    Pixels, Point, Render, RenderImage, Styled, StyledImage, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowOptions, canvas, div, img, point, prelude::*, px, quad, rgb, rgba,
    size,
};
use gpui_platform::application;
use ksni::blocking::TrayMethods as _;
use specrust_app::{AppActor, AppCommand};
use specrust_cli::StartMode;
use specrust_config::{ClipboardGroup, Settings};
use specrust_domain::{CaptureMode, ExportAction, RecordingMode, VideoFormat};
use specrust_ipc::{
    ACTIVE_SHORTCUT_FLAGS, EventQueue, IpcEvent, KGlobalAccelClient, ServiceHandle, ShortcutEditor,
    format_key_sequence_list, parse_key_sequence_list,
};

use crate::annotate::{self, ShapeTool};
use crate::capture::{self, CaptureFrame, RuntimePlatform, grab_mode_for_capture_mode};
use crate::clipboard::ClipboardOwner;
use crate::config as app_config;
use crate::export;
use crate::i18n;
use crate::identity;
use crate::integration;
use crate::record::{self, DEFAULT_FPS, RecordConfig, RecordingHandle};
use crate::region::{
    self, FrameRect, OverlayConfig, OverlaySession, RegionFinalizeAction, RegionOutcome,
    RegionOverlay,
};
use crate::tray::SpecRustTray;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoCapturePolicy {
    pub include_pointer: bool,
    pub include_decorations: bool,
    pub include_shadow: bool,
    pub save: bool,
    pub copy_image: bool,
    pub copy_path: bool,
    pub no_notify: bool,
    pub explicit_output: Option<PathBuf>,
}

impl AutoCapturePolicy {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            include_pointer: settings.gui.include_pointer,
            include_decorations: settings.gui.include_decorations,
            include_shadow: settings.gui.include_shadow,
            save: settings.general.auto_save_image,
            copy_image: settings.general.clipboard_group == ClipboardGroup::PostScreenshotCopyImage,
            copy_path: settings.general.clipboard_group
                == ClipboardGroup::PostScreenshotCopyLocation,
            no_notify: false,
            explicit_output: None,
        }
    }
}

/// Política pura a partir do `AppCommand::Capture` resolvido (inclusive quando
/// encaminhado pela segunda instância via D-Bus). `None` em `actions` preserva
/// o comportamento legado baseado em settings para atalhos/comandos D-Bus.
pub fn policy_from_capture_command(
    settings: &Settings,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
    output: Option<&str>,
    no_notify: bool,
    actions: Option<ExportAction>,
) -> AutoCapturePolicy {
    let mut policy = AutoCapturePolicy::from_settings(settings);
    policy.include_pointer = include_pointer;
    policy.include_decorations = include_decorations;
    policy.include_shadow = include_shadow;
    policy.no_notify = no_notify;
    if let Some(actions) = actions {
        policy.save = actions.contains(ExportAction::SAVE);
        policy.copy_image = actions.contains(ExportAction::COPY_IMAGE);
        policy.copy_path = actions.contains(ExportAction::COPY_PATH);
    }
    if let Some(output) = output {
        policy.save = true;
        policy.explicit_output = Some(export::output_argument_path(output));
    }
    policy
}

/// Decisão pura para um pedido de início de gravação na UI. Qualquer estado
/// pendente exige rollback do ator (evita `FinishRecording` órfão/keepalive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingStartDisposition {
    Proceed,
    Rollback,
}

pub const fn recording_start_disposition(
    recording_active: bool,
    recording_finalizing: bool,
    record_region_pending: bool,
) -> RecordingStartDisposition {
    if recording_active || recording_finalizing || record_region_pending {
        RecordingStartDisposition::Rollback
    } else {
        RecordingStartDisposition::Proceed
    }
}

/// Alvo de "Salvar": sobrescreve o arquivo atual quando conhecido e suportado,
/// ou gera um autosave quando ainda não há caminho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveTarget {
    Overwrite(PathBuf),
    Autosave,
}

pub fn save_target_for(
    current_image_path: Option<&Path>,
    settings: &Settings,
) -> Result<SaveTarget, String> {
    match current_image_path {
        None => Ok(SaveTarget::Autosave),
        Some(path) => {
            export::validate_image_format_for_path(path, settings)?;
            Ok(SaveTarget::Overwrite(path.to_path_buf()))
        }
    }
}

/// O processo primário (GUI/daemon) só encerra por opção explícita do usuário
/// (`quitAfterSaveCopyExport`). Ativações `--background` encaminhadas por D-Bus
/// não matam D-Bus, bandeja nem atalhos globais: a saída pós-exportação nesse
/// modo pertence apenas ao processo curto `run_background`.
pub const fn primary_quit_after_capture(
    _start_mode: StartMode,
    quit_after_save_copy_export: bool,
) -> bool {
    quit_after_save_copy_export
}

#[derive(Debug, Clone)]
pub enum Startup {
    Dialog,
    Daemon,
    AutoCapture {
        grab_mode: i32,
        policy: AutoCapturePolicy,
    },
    Record {
        mode: RecordingMode,
        output: Option<String>,
    },
    EditExisting(PathBuf),
}

/// Política de primeiro uso: só `Startup::Dialog` abre a tela de setup; uma
/// captura/gravação/edição explícita nunca é interceptada nem descartada.
/// Devolve o startup efetivo e o pendente para retomada após o setup.
fn first_use_startup(startup: Startup, needs_setup: bool) -> (Startup, Option<Startup>) {
    if needs_setup && matches!(startup, Startup::Dialog) {
        (Startup::Dialog, Some(startup))
    } else {
        (startup, None)
    }
}

/// Retoma a ação pendente depois do setup; sem pendente, abre a tela inicial.
fn resume_after_setup(pending: Option<Startup>) -> Startup {
    pending.unwrap_or(Startup::Dialog)
}

/// Layout responsivo da tela de setup: viewports pequenos empilham em uma
/// coluna com menos padding e mantêm os botões fora da área de rolagem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetupLayout {
    pub compact: bool,
    pub columns: usize,
    pub outer_padding: f32,
    pub card_width: f32,
    pub content_max_width: f32,
}

pub fn setup_layout_for(width: f32, height: f32) -> SetupLayout {
    if width < 700.0 || height < 500.0 {
        SetupLayout {
            compact: true,
            columns: 1,
            outer_padding: 12.0,
            card_width: 0.0,
            content_max_width: 540.0,
        }
    } else {
        SetupLayout {
            compact: false,
            columns: 2,
            outer_padding: 24.0,
            card_width: 350.0,
            content_max_width: 840.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Launch,
    Viewer,
    Settings,
    Setup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorTool {
    None,
    Crop,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Highlighter,
    Freehand,
    Blur,
    Pixelate,
    Text,
    Number,
}

impl EditorTool {
    const VIEWER_ORDER: [EditorTool; 12] = [
        EditorTool::None,
        EditorTool::Crop,
        EditorTool::Freehand,
        EditorTool::Highlighter,
        EditorTool::Line,
        EditorTool::Arrow,
        EditorTool::Rectangle,
        EditorTool::Ellipse,
        EditorTool::Pixelate,
        EditorTool::Blur,
        EditorTool::Text,
        EditorTool::Number,
    ];

    fn icon(self) -> region::OverlayIcon {
        match self {
            EditorTool::None => region::OverlayIcon::Move,
            EditorTool::Crop => region::OverlayIcon::Crop,
            EditorTool::Rectangle => region::OverlayIcon::Rectangle,
            EditorTool::Ellipse => region::OverlayIcon::Ellipse,
            EditorTool::Line => region::OverlayIcon::Line,
            EditorTool::Arrow => region::OverlayIcon::Arrow,
            EditorTool::Highlighter => region::OverlayIcon::Highlighter,
            EditorTool::Freehand => region::OverlayIcon::Freehand,
            EditorTool::Blur => region::OverlayIcon::Blur,
            EditorTool::Pixelate => region::OverlayIcon::Pixelate,
            EditorTool::Text => region::OverlayIcon::Text,
            EditorTool::Number => region::OverlayIcon::Number,
        }
    }

    fn label(self) -> &'static str {
        match self {
            EditorTool::None => "Nenhuma",
            EditorTool::Crop => "Cortar",
            EditorTool::Rectangle => "Retângulo",
            EditorTool::Ellipse => "Elipse",
            EditorTool::Line => "Linha",
            EditorTool::Arrow => "Seta",
            EditorTool::Highlighter => "Marca-texto",
            EditorTool::Freehand => "Mão livre",
            EditorTool::Blur => "Desfoque",
            EditorTool::Pixelate => "Pixelado",
            EditorTool::Text => "Texto",
            EditorTool::Number => "Número",
        }
    }

    fn id(self) -> &'static str {
        match self {
            EditorTool::None => "editor-tool-none",
            EditorTool::Crop => "editor-tool-crop",
            EditorTool::Rectangle => "editor-tool-rectangle",
            EditorTool::Ellipse => "editor-tool-ellipse",
            EditorTool::Line => "editor-tool-line",
            EditorTool::Arrow => "editor-tool-arrow",
            EditorTool::Highlighter => "editor-tool-highlighter",
            EditorTool::Freehand => "editor-tool-freehand",
            EditorTool::Blur => "editor-tool-blur",
            EditorTool::Pixelate => "editor-tool-pixelate",
            EditorTool::Text => "editor-tool-text",
            EditorTool::Number => "editor-tool-number",
        }
    }

    fn shape(self) -> Option<ShapeTool> {
        Some(match self {
            EditorTool::Rectangle => ShapeTool::Rectangle,
            EditorTool::Ellipse => ShapeTool::Ellipse,
            EditorTool::Line => ShapeTool::Line,
            EditorTool::Arrow => ShapeTool::Arrow,
            EditorTool::Highlighter => ShapeTool::Highlighter,
            EditorTool::Blur => ShapeTool::Blur,
            EditorTool::Pixelate => ShapeTool::Pixelate,
            EditorTool::None
            | EditorTool::Crop
            | EditorTool::Freehand
            | EditorTool::Text
            | EditorTool::Number => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingToggle {
    AutoSaveImage,
    CloseAfterOcr,
    IncludePointer,
    IncludeDecorations,
    IncludeShadow,
    ReleaseToCapture,
    LightMaskColor,
    QuitAfterSave,
    VideoSystemAudio,
    VideoMicrophone,
    VideoIncludePointer,
}

impl SettingToggle {
    fn label(self) -> &'static str {
        match self {
            SettingToggle::AutoSaveImage => "Salvar automaticamente",
            SettingToggle::CloseAfterOcr => "Fechar após OCR",
            SettingToggle::IncludePointer => "Incluir ponteiro",
            SettingToggle::IncludeDecorations => "Incluir decorações",
            SettingToggle::IncludeShadow => "Incluir sombra",
            SettingToggle::ReleaseToCapture => "Aceitar região ao soltar o mouse",
            SettingToggle::LightMaskColor => "Máscara clara na seleção de região",
            SettingToggle::QuitAfterSave => "Sair após salvar/copiar",
            SettingToggle::VideoSystemAudio => "Áudio do sistema na gravação",
            SettingToggle::VideoMicrophone => "Microfone na gravação",
            SettingToggle::VideoIncludePointer => "Ponteiro na gravação",
        }
    }

    fn id(self) -> &'static str {
        match self {
            SettingToggle::AutoSaveImage => "setting-auto-save",
            SettingToggle::CloseAfterOcr => "setting-close-after-ocr",
            SettingToggle::IncludePointer => "setting-include-pointer",
            SettingToggle::IncludeDecorations => "setting-include-decorations",
            SettingToggle::IncludeShadow => "setting-include-shadow",
            SettingToggle::ReleaseToCapture => "setting-release-to-capture",
            SettingToggle::LightMaskColor => "setting-light-mask",
            SettingToggle::QuitAfterSave => "setting-quit-after-save",
            SettingToggle::VideoSystemAudio => "setting-video-system-audio",
            SettingToggle::VideoMicrophone => "setting-video-microphone",
            SettingToggle::VideoIncludePointer => "setting-video-pointer",
        }
    }
}

const CAPTURE_MODES: [CaptureMode; 7] = [
    CaptureMode::RectangularRegion,
    CaptureMode::AllScreens,
    CaptureMode::AllScreensScaled,
    CaptureMode::CurrentScreen,
    CaptureMode::ActiveWindow,
    CaptureMode::WindowUnderCursor,
    CaptureMode::FullScreen,
];

const IMAGE_FORMATS: [&str; 7] = ["png", "jpeg", "webp", "gif", "bmp", "tiff", "ico"];

fn capture_mode_label(mode: CaptureMode) -> &'static str {
    match mode {
        CaptureMode::RectangularRegion => "Região retangular",
        CaptureMode::AllScreens | CaptureMode::FullScreen => "Todas as telas",
        CaptureMode::AllScreensScaled => "Todas as telas (escalada)",
        CaptureMode::CurrentScreen => "Tela atual",
        CaptureMode::ActiveWindow => "Janela ativa",
        CaptureMode::WindowUnderCursor => "Janela sob o cursor",
    }
}

fn next_capture_mode(current: CaptureMode) -> CaptureMode {
    let position = CAPTURE_MODES
        .iter()
        .position(|mode| *mode == current)
        .unwrap_or(0);
    CAPTURE_MODES[(position + 1) % CAPTURE_MODES.len()]
}

const CAPTURE_DELAYS: [f64; 6] = [0.0, 1.0, 2.0, 3.0, 5.0, 10.0];

fn next_capture_delay(current: f64) -> f64 {
    let position = CAPTURE_DELAYS
        .iter()
        .position(|delay| (*delay - current).abs() < 0.05)
        .unwrap_or(0);
    CAPTURE_DELAYS[(position + 1) % CAPTURE_DELAYS.len()]
}

const VIDEO_FORMATS: [VideoFormat; 4] = [
    VideoFormat::WebmVp9,
    VideoFormat::Mp4H264,
    VideoFormat::WebP,
    VideoFormat::Gif,
];

fn next_video_format(current: VideoFormat) -> VideoFormat {
    let position = VIDEO_FORMATS
        .iter()
        .position(|format| *format == current)
        .unwrap_or(0);
    VIDEO_FORMATS[(position + 1) % VIDEO_FORMATS.len()]
}

fn video_format_label(format: VideoFormat) -> &'static str {
    match format {
        VideoFormat::WebmVp9 => "WebM (VP9/Opus)",
        VideoFormat::Mp4H264 => "MP4 (H.264/AAC)",
        VideoFormat::WebP => "WebP animado",
        VideoFormat::Gif => "GIF",
    }
}

fn next_image_format(current: &str) -> &'static str {
    let current = current.trim().trim_start_matches('.').to_ascii_lowercase();
    match IMAGE_FORMATS.iter().position(|format| *format == current) {
        Some(position) => IMAGE_FORMATS[(position + 1) % IMAGE_FORMATS.len()],
        None => "png",
    }
}

#[derive(Clone)]
struct DisplayedImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    render: Arc<RenderImage>,
    title: String,
}

struct PendingRegionCapture {
    frame: Rc<CaptureFrame>,
    policy: AutoCapturePolicy,
    record_region: bool,
    record_output: Option<String>,
}

pub struct SpecRustApp {
    settings: Settings,
    page: Page,
    image: Option<DisplayedImage>,
    status: Option<String>,
    error: Option<String>,
    platform: RuntimePlatform,
    ocr_text: Option<String>,
    ocr_running: bool,
    editor_tool: EditorTool,
    editor_color_index: usize,
    editor_stroke_width: u32,
    editor_strength: u32,
    history_redo: Vec<DisplayedImage>,
    drag_start: Option<(f64, f64)>,
    drag_current: Option<(f64, f64)>,
    drag_points: Vec<(f64, f64)>,
    history: Vec<DisplayedImage>,
    stage_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    region_pending: bool,
    ocr_available: Vec<String>,
    pending_policy: Option<AutoCapturePolicy>,
    pending_region_capture: Option<PendingRegionCapture>,
    region_overlay_session: Option<OverlaySession>,
    remembered_selection: Option<specrust_config::RectF>,
    main_window: Option<AnyWindowHandle>,
    recording: Option<RecordingHandle>,
    recording_finalizing: bool,
    quit_after_recording: bool,
    clipboard_owner: ClipboardOwner,
    service: Option<ServiceHandle>,
    ipc_actor: AppActor,
    record_region_pending: bool,
    record_region_output: Option<String>,
    current_image_path: Option<PathBuf>,
    tray: Option<ksni::blocking::Handle<SpecRustTray>>,
    ipc_queues: Vec<EventQueue>,
    next_marker: u32,
    shortcut_editor: ShortcutEditor,
    setup_report: Option<integration::IntegrationReport>,
    pending_startup: Option<Startup>,
    setup_dismissed: bool,
    setup_installing: bool,
}

const COMPRESSION_QUALITIES: [u32; 8] = [60, 70, 75, 80, 85, 90, 95, 100];

fn next_compression_quality(current: u32) -> u32 {
    let position = COMPRESSION_QUALITIES
        .iter()
        .position(|quality| *quality == current)
        .unwrap_or(COMPRESSION_QUALITIES.len() - 1);
    COMPRESSION_QUALITIES[(position + 1) % COMPRESSION_QUALITIES.len()]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingTextKind {
    ImageSaveLocation,
    ImageFilenameTemplate,
    VideoSaveLocation,
    VideoFilenameTemplate,
}

fn request_setting_text(
    title: &str,
    prompt: &str,
    initial: &str,
) -> Result<Option<String>, String> {
    let dialogs: [(&str, Vec<String>); 2] = [
        (
            "kdialog",
            vec![
                "--title".to_string(),
                title.to_string(),
                "--inputbox".to_string(),
                prompt.to_string(),
                initial.to_string(),
            ],
        ),
        (
            "zenity",
            vec![
                format!("--title={title}"),
                "--entry".to_string(),
                format!("--text={prompt}"),
                format!("--entry-text={initial}"),
            ],
        ),
    ];
    for (program, args) in dialogs {
        let output = match std::process::Command::new(program).args(&args).output() {
            Ok(output) => output,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("falha ao abrir {program}: {error}")),
        };
        if output.status.success() {
            return Ok(Some(
                String::from_utf8_lossy(&output.stdout).trim().to_string(),
            ));
        }
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        return Err(format!(
            "{program} falhou: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Err("kdialog/zenity indisponível para editar preferências".to_string())
}

pub(crate) fn request_annotation_text() -> Result<Option<String>, String> {
    if let Ok(value) = std::env::var("SPECRUST_ANNOTATION_TEXT") {
        let trimmed = value.trim().to_string();
        return Ok((!trimmed.is_empty()).then_some(trimmed));
    }
    let dialogs: [(&str, &[&str]); 2] = [
        (
            "kdialog",
            &["--title", "SpecRust", "--inputbox", "Texto da anotação:"],
        ),
        (
            "zenity",
            &["--title=SpecRust", "--entry", "--text=Texto da anotação:"],
        ),
    ];
    for (program, args) in dialogs {
        let output = match std::process::Command::new(program).args(args).output() {
            Ok(output) => output,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("falha ao abrir {program}: {error}")),
        };
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok((!text.is_empty()).then_some(text));
        }
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        return Err(format!(
            "{program} falhou: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Err("kdialog/zenity indisponível para anotação de texto".to_string())
}

fn request_shortcut_text(label: &str, current: &str) -> Result<Option<String>, String> {
    if let Ok(value) = std::env::var("SPECRUST_SHORTCUT_INPUT") {
        return Ok(Some(value));
    }
    let prompt = format!("Atalhos para {label} (separados por vírgula; ex.: Meta+Shift+S, Print):");
    let dialogs: [(&str, Vec<String>); 2] = [
        (
            "kdialog",
            vec![
                "--title".to_string(),
                "SpecRust".to_string(),
                "--inputbox".to_string(),
                prompt.clone(),
                current.to_string(),
            ],
        ),
        (
            "zenity",
            vec![
                "--title=SpecRust".to_string(),
                "--entry".to_string(),
                format!("--text={prompt}"),
                format!("--entry-text={current}"),
            ],
        ),
    ];
    for (program, args) in dialogs {
        let output = match std::process::Command::new(program).args(&args).output() {
            Ok(output) => output,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("falha ao abrir {program}: {error}")),
        };
        if output.status.success() {
            return Ok(Some(
                String::from_utf8_lossy(&output.stdout).trim().to_string(),
            ));
        }
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        return Err(format!(
            "{program} falhou: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Err("kdialog/zenity indisponível para editar atalhos".to_string())
}

fn displayed_image_rect(
    stage: Bounds<Pixels>,
    image_width: u32,
    image_height: u32,
) -> (f64, f64, f64, f64) {
    let stage_width = stage.size.width.as_f32() as f64;
    let stage_height = stage.size.height.as_f32() as f64;
    if stage_width <= 0.0 || stage_height <= 0.0 || image_width == 0 || image_height == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let scale = (stage_width / image_width as f64).min(stage_height / image_height as f64);
    let display_width = image_width as f64 * scale;
    let display_height = image_height as f64 * scale;
    let origin_x = stage.origin.x.as_f32() as f64 + (stage_width - display_width) / 2.0;
    let origin_y = stage.origin.y.as_f32() as f64 + (stage_height - display_height) / 2.0;
    (origin_x, origin_y, display_width, display_height)
}

fn window_to_image(
    position: Point<Pixels>,
    stage: Bounds<Pixels>,
    image_width: u32,
    image_height: u32,
) -> Option<(f64, f64)> {
    let (origin_x, origin_y, display_width, display_height) =
        displayed_image_rect(stage, image_width, image_height);
    if display_width <= 0.0 || display_height <= 0.0 {
        return None;
    }
    let x = (position.x.as_f32() as f64 - origin_x) / display_width * image_width as f64;
    let y = (position.y.as_f32() as f64 - origin_y) / display_height * image_height as f64;
    if x < 0.0 || y < 0.0 || x > image_width as f64 || y > image_height as f64 {
        return None;
    }
    Some((
        x.clamp(0.0, image_width as f64),
        y.clamp(0.0, image_height as f64),
    ))
}

fn image_to_window(
    image_point: (f64, f64),
    stage: Bounds<Pixels>,
    image_width: u32,
    image_height: u32,
) -> Point<Pixels> {
    let (origin_x, origin_y, display_width, display_height) =
        displayed_image_rect(stage, image_width, image_height);
    let x = origin_x + image_point.0 / image_width.max(1) as f64 * display_width;
    let y = origin_y + image_point.1 / image_height.max(1) as f64 * display_height;
    point(px(x as f32), px(y as f32))
}

pub(crate) fn render_image_from_rgba(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Arc<RenderImage>, String> {
    let mut bgra = rgba.to_vec();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(width, height, bgra)
        .ok_or_else(|| "dimensões inválidas da captura".to_string())?;
    let frame = image::Frame::new(buffer);
    let frames = smallvec::SmallVec::from_elem(frame, 1);
    Ok(Arc::new(RenderImage::new(frames)))
}

/// Opções da janela principal com identidade desktop completa.
///
/// `app_id`, `titlebar.title` e `window_decorations: Server` fazem o KDE Plasma
/// Wayland emitir `app_id`/`title` e solicitar decoração `ServerSide` (barra
/// Breeze), associando a janela ao `.desktop` (`StartupWMClass`) e à taskbar.
/// `icon` preenche `_NET_WM_ICON` no X11. Nenhuma barra client-side é criada.
pub fn main_window_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(identity::APP_NAME.into()),
            ..Default::default()
        }),
        icon: Some(Arc::new(
            identity::window_icon_rgba().expect("ícone PNG embutido válido"),
        )),
        app_id: Some(identity::APP_ID.to_string()),
        window_decorations: Some(WindowDecorations::Server),
        ..Default::default()
    }
}

impl SpecRustApp {
    fn new(service: Option<ServiceHandle>) -> Self {
        let settings = app_config::load_settings();
        let platform = capture::detect_runtime_platform();
        let screen_count = capture::runtime_screens(platform.is_x11).len();
        let (grab_modes, shutter_modes) =
            capture::platform_modes_for(platform.platform, screen_count, None);
        let tray_queue = service
            .as_ref()
            .map(|handle| handle.events().clone())
            .unwrap_or_default();
        let ipc_queues = vec![tray_queue.clone()];
        let tray = if std::env::var_os("SPECRUST_GPUI_NO_TRAY").is_some() {
            None
        } else {
            match SpecRustTray::new(tray_queue)
                .assume_sni_available(true)
                .spawn()
            {
                Ok(handle) => {
                    eprintln!("SPECRUST_TRAY_READY id=org.specrust.SpecRust");
                    Some(handle)
                }
                Err(error) => {
                    eprintln!("SPECRUST_TRAY unavailable={error}");
                    None
                }
            }
        };
        let mut shortcut_editor = ShortcutEditor::new();
        if std::env::var_os("SPECRUST_MAIN_NO_KGLOBALACCEL").is_none()
            && let Ok(client) = KGlobalAccelClient::connect()
            && let Ok(current) = client.read_current_shortcuts()
            && !current.is_empty()
        {
            shortcut_editor = ShortcutEditor::with_saved(&current);
        }
        Self {
            settings,
            page: Page::Launch,
            image: None,
            status: None,
            error: None,
            platform,
            ocr_text: None,
            ocr_running: false,
            editor_tool: EditorTool::None,
            editor_color_index: 0,
            editor_stroke_width: region::STROKE_WIDTH_DEFAULT,
            editor_strength: region::STRENGTH_DEFAULT,
            history_redo: Vec::new(),
            drag_start: None,
            drag_current: None,
            drag_points: Vec::new(),
            history: Vec::new(),
            stage_bounds: Rc::new(Cell::new(None)),
            region_pending: false,
            ocr_available: crate::ocr::available_languages(None),
            pending_policy: None,
            pending_region_capture: None,
            region_overlay_session: None,
            remembered_selection: None,
            main_window: None,
            recording: None,
            recording_finalizing: false,
            quit_after_recording: false,
            clipboard_owner: ClipboardOwner::new(),
            service,
            ipc_actor: AppActor::new(grab_modes, shutter_modes),
            record_region_pending: false,
            record_region_output: None,
            current_image_path: None,
            tray,
            ipc_queues,
            next_marker: 1,
            shortcut_editor,
            setup_report: None,
            pending_startup: None,
            setup_dismissed: false,
            setup_installing: false,
        }
    }

    fn show_main_window(&mut self, cx: &mut Context<Self>) {
        if self.main_window.is_some() {
            return;
        }
        let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
        let options = main_window_options(bounds);
        let root_entity = cx.entity();
        let state_entity = cx.entity();
        let close_entity = cx.entity();
        let opening = cx.open_window(options, move |window, cx| {
            let entity = close_entity.clone();
            window.on_window_should_close(cx, move |_, cx| {
                let entity = entity.clone();
                cx.defer(move |cx| {
                    entity.update(cx, |app, cx| {
                        if app.service.is_some() {
                            // Em modo daemon com serviço D-Bus ativo, fechar a
                            // janela apenas a esconde: bandeja, D-Bus e atalhos
                            // continuam vivos até um Sair explícito.
                            app.close_main_window(cx);
                        } else {
                            app.request_quit(cx);
                        }
                    });
                });
                true
            });
            root_entity
        });
        cx.spawn(async move |_this, cx| {
            if let Ok(handle) = opening.await {
                let any: AnyWindowHandle = handle.into();
                state_entity.update(cx, |app, cx| {
                    if app.recording.is_some() || app.recording_finalizing {
                        let _ = any.update(cx, |_, window, _| window.remove_window());
                    } else {
                        app.main_window = Some(any);
                    }
                });
            }
        })
        .detach();
        cx.activate(true);
    }

    fn close_main_window(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.main_window.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }

    fn region_overlay_enabled(&self, cx: &App) -> bool {
        std::env::var_os("SPECRUST_REGION_NO_OVERLAY").is_none()
            && std::env::var_os("GPUI_HEADLESS").is_none()
            && !cx.displays().is_empty()
    }

    fn start(&mut self, startup: Startup, cx: &mut Context<Self>) {
        match startup {
            Startup::Dialog => {
                if !self.setup_dismissed && integration::onboarding_needed() {
                    self.page = Page::Setup;
                    self.status = Some("Configure a integração e os atalhos globais".to_string());
                } else {
                    self.status = Some("SpecRust pronto".to_string());
                }
                cx.notify();
            }
            Startup::Daemon => {
                self.status = Some("SpecRust em segundo plano".to_string());
                cx.notify();
            }
            Startup::AutoCapture { grab_mode, policy } => {
                if grab_mode == capture::GRAB_REGION {
                    self.pending_policy = Some(policy.clone());
                    if self.region_overlay_enabled(cx) {
                        self.begin_region_overlay_capture(policy, cx);
                    } else {
                        self.do_capture(grab_mode, cx);
                        self.show_main_window(cx);
                    }
                } else {
                    self.pending_policy = Some(policy);
                    self.do_capture(grab_mode, cx);
                    cx.notify();
                }
            }
            Startup::Record { mode, output } => match mode {
                RecordingMode::Region => {
                    self.record_region_pending = true;
                    self.record_region_output = output.clone();
                    let policy = AutoCapturePolicy::from_settings(&self.settings);
                    self.pending_policy = Some(policy.clone());
                    if self.region_overlay_enabled(cx) {
                        self.begin_region_overlay_capture(policy, cx);
                    } else {
                        self.do_capture(capture::GRAB_REGION, cx);
                        if self.error.is_some() || self.image.is_none() {
                            self.record_region_pending = false;
                            self.record_region_output = None;
                        }
                        self.show_main_window(cx);
                    }
                }
                RecordingMode::Screen | RecordingMode::Window => {
                    self.begin_recording(mode, output, None, None, cx);
                    cx.notify();
                }
            },
            Startup::EditExisting(path) => {
                self.open_existing(&path);
                cx.notify();
            }
        }
    }

    fn open_existing(&mut self, path: &Path) {
        match export::load_image_file(path) {
            Ok(loaded) => match render_image_from_rgba(loaded.width, loaded.height, &loaded.rgba) {
                Ok(render) => {
                    self.image = Some(DisplayedImage {
                        width: loaded.width,
                        height: loaded.height,
                        rgba: loaded.rgba,
                        render,
                        title: loaded.title,
                    });
                    self.page = Page::Viewer;
                    self.ocr_text = None;
                    self.history.clear();
                    self.history_redo.clear();
                    self.editor_tool = EditorTool::None;
                    self.error = None;
                    self.current_image_path = Some(path.to_path_buf());
                    self.next_marker = 1;
                    self.status = Some(format!("Aberto: {}", path.display()));
                }
                Err(error) => {
                    self.status = None;
                    self.error = Some(error);
                }
            },
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao abrir imagem: {error}"));
            }
        }
    }

    fn emit_screenshot_taken(&self, path: &Path) {
        if let Some(service) = &self.service {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let _ = service.emit_screenshot_taken(name);
        }
    }

    fn emit_screenshot_failed(&self, message: &str) {
        if let Some(service) = &self.service {
            let _ = service.emit_screenshot_failed(message);
        }
    }

    fn emit_recording_taken(&self, path: &Path) {
        if let Some(service) = &self.service {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let _ = service.emit_recording_taken(name);
        }
    }

    fn emit_recording_failed(&self, message: &str) {
        if let Some(service) = &self.service {
            let _ = service.emit_recording_failed(message);
        }
    }

    fn set_tray_recording(&self, recording: bool) {
        if let Some(tray) = &self.tray {
            tray.update(|tray| tray.set_recording(recording));
        }
    }

    fn spawn_ipc_poll(&mut self, cx: &mut Context<Self>) {
        if self.ipc_queues.is_empty() {
            return;
        }
        let queues = self.ipc_queues.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let mut events = Vec::new();
                for queue in &queues {
                    events.extend(queue.drain());
                }
                if events.is_empty() {
                    continue;
                }
                if this
                    .update(cx, |app: &mut SpecRustApp, cx| {
                        app.handle_ipc_events(events, cx)
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn handle_ipc_events(&mut self, events: Vec<IpcEvent>, cx: &mut Context<Self>) {
        let mut commands = Vec::new();
        let mut stop_recording = false;
        let mut quit = false;
        for event in events {
            if let IpcEvent::Action(request) = &event {
                if request.action_name == crate::tray::TRAY_STOP_RECORDING_ACTION {
                    stop_recording = true;
                    continue;
                }
                if request.action_name == crate::tray::TRAY_QUIT_ACTION {
                    quit = true;
                    continue;
                }
            }
            let settings = &self.settings;
            let actor = &mut self.ipc_actor;
            commands.extend(actor.handle_ipc_event(event, settings));
        }
        if quit {
            self.request_quit(cx);
            return;
        }
        if stop_recording && self.recording.is_some() {
            self.stop_recording(cx);
        }
        if commands.is_empty() {
            return;
        }
        eprintln!("SPECRUST_MAIN_IPC commands={}", commands.len());
        for command in commands {
            eprintln!("SPECRUST_MAIN_CMD command={command:?}");
            self.execute_app_command(command, cx);
        }
        cx.notify();
    }

    fn execute_app_command(&mut self, command: AppCommand, cx: &mut Context<Self>) {
        match command {
            AppCommand::Capture {
                grab_mode,
                delay_ms,
                include_pointer,
                include_decorations,
                include_shadow,
                output,
                no_notify,
                export_actions,
                ..
            } => {
                let policy = policy_from_capture_command(
                    &self.settings,
                    include_pointer,
                    include_decorations,
                    include_shadow,
                    output.as_deref(),
                    no_notify,
                    export_actions,
                );
                // Nunca encerrar o primário por ativação encaminhada (ver
                // `primary_quit_after_capture`): o encerramento de `--background`
                // ocorre somente no processo curto `run_background`.
                let grab_bits = capture::grab_bits_for_grab_mode(grab_mode);
                if grab_bits == capture::GRAB_REGION && self.region_overlay_enabled(cx) {
                    self.close_main_window(cx);
                    self.main_window = None;
                    self.record_region_pending = false;
                    self.record_region_output = None;
                    let wait_ms = (delay_ms.max(0) as u64).saturating_add(150);
                    self.schedule_region_capture_after_hide(policy, wait_ms, cx);
                } else {
                    if delay_ms > 0 {
                        std::thread::sleep(Duration::from_millis(delay_ms as u64));
                    }
                    self.pending_policy = Some(policy);
                    self.do_capture(grab_bits, cx);
                }
            }
            AppCommand::StartRecording {
                mode,
                include_pointer,
                output,
            } => {
                if mode == RecordingMode::Region {
                    if self.region_overlay_enabled(cx) {
                        if recording_start_disposition(
                            self.recording.is_some(),
                            self.recording_finalizing,
                            self.record_region_pending,
                        ) == RecordingStartDisposition::Rollback
                        {
                            self.ipc_actor.rollback_recording_start();
                            cx.notify();
                            return;
                        }
                        self.close_main_window(cx);
                        self.main_window = None;
                        self.record_region_pending = true;
                        self.record_region_output = output;
                        let policy = AutoCapturePolicy::from_settings(&self.settings);
                        self.schedule_region_capture_after_hide(policy, 150, cx);
                    } else {
                        self.start_record_region(output, cx);
                    }
                } else {
                    self.begin_recording(mode, output, Some(include_pointer), None, cx);
                }
            }
            AppCommand::FinishRecording => {
                if self.recording.is_some() {
                    self.stop_recording(cx);
                }
            }
            AppCommand::OpenDialog { .. } => {
                self.error = None;
                if !self.setup_dismissed && integration::onboarding_needed() {
                    self.page = Page::Setup;
                    self.setup_report = None;
                    self.status = Some("Configure a integração e os atalhos globais".to_string());
                } else {
                    self.page = Page::Launch;
                    self.status = Some(if self.recording.is_some() {
                        "Gravando… use o botão Parar gravação para finalizar".to_string()
                    } else {
                        "SpecRust pronto".to_string()
                    });
                }
                if self.main_window.is_none() {
                    self.show_main_window(cx);
                }
            }
            AppCommand::EditExisting { path, .. } => {
                self.open_existing(Path::new(&path));
            }
            AppCommand::OpenUris { uris } => {
                for uri in uris {
                    let raw = uri.strip_prefix("file://").unwrap_or(&uri);
                    let path = Path::new(raw);
                    if path.exists() {
                        self.open_existing(path);
                        break;
                    }
                }
            }
            AppCommand::PrintAndQuit { text } => {
                print!("{text}");
            }
            AppCommand::Quit => self.request_quit(cx),
        }
    }

    fn do_capture(&mut self, grab_mode: i32, cx: &mut Context<Self>) {
        let policy = self
            .pending_policy
            .take()
            .unwrap_or_else(|| AutoCapturePolicy::from_settings(&self.settings));
        let result: Result<CaptureFrame, _> = capture::capture(
            grab_mode,
            policy.include_pointer,
            policy.include_decorations,
            policy.include_shadow,
        );
        match result {
            Ok(frame) => {
                self.apply_captured_frame(frame, policy, grab_mode == capture::GRAB_REGION, cx);
            }
            Err(error) => {
                let message = format!("Falha na captura: {error}");
                self.emit_screenshot_failed(&message);
                self.status = None;
                self.error = Some(message);
                cx.notify();
            }
        }
    }

    fn apply_captured_frame(
        &mut self,
        frame: CaptureFrame,
        policy: AutoCapturePolicy,
        region_pending: bool,
        cx: &mut Context<Self>,
    ) {
        match render_image_from_rgba(frame.width, frame.height, &frame.rgba) {
            Ok(render) => {
                let title = frame.title.clone();
                let result_line = format!(
                    "SPECRUST_MAIN_CAPTURE_RESULT backend={} ok=true width={} height={} scale={} logical={},{} sub_geometries={} screen={} viewer=true output=",
                    frame.backend,
                    frame.width,
                    frame.height,
                    frame.scale,
                    frame.logical_x,
                    frame.logical_y,
                    frame.sub_geometries_string(),
                    frame.screen.as_deref().unwrap_or("")
                );
                self.image = Some(DisplayedImage {
                    width: frame.width,
                    height: frame.height,
                    rgba: frame.rgba,
                    render,
                    title,
                });
                eprintln!("{result_line}");
                self.page = Page::Viewer;
                self.error = None;
                self.ocr_text = None;
                self.ocr_running = false;
                self.history.clear();
                self.history_redo.clear();
                self.drag_start = None;
                self.drag_current = None;
                self.drag_points.clear();
                self.next_marker = 1;
                self.region_pending = region_pending;
                self.editor_tool = if self.region_pending {
                    EditorTool::Crop
                } else {
                    EditorTool::None
                };
                self.status = Some(if self.region_pending {
                    "Arraste na captura para selecionar a região".to_string()
                } else {
                    format!(
                        "Capturado via {} ({}x{} @ {}x)",
                        frame.backend, frame.width, frame.height, frame.scale
                    )
                });
                self.current_image_path = None;
                self.apply_capture_policy(policy);
            }
            Err(error) => {
                self.emit_screenshot_failed(&error);
                self.status = None;
                self.error = Some(error);
            }
        }
        cx.notify();
    }

    fn remembered_selection_frame(&self, frame: &CaptureFrame) -> Option<FrameRect> {
        let rect = match self.settings.general.remember_selection_rect {
            specrust_config::RememberSelectionRect::Never => return None,
            specrust_config::RememberSelectionRect::UntilClosed => self.remembered_selection,
            specrust_config::RememberSelectionRect::Always => {
                Some(self.settings.gui.selection_rect)
            }
        }?;
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }
        let scale = if frame.scale > 0.0 { frame.scale } else { 1.0 };
        let frame_rect = FrameRect::new(
            (rect.x - frame.logical_x) * scale,
            (rect.y - frame.logical_y) * scale,
            rect.width * scale,
            rect.height * scale,
        );
        frame_rect.clamped(FrameRect::new(
            0.0,
            0.0,
            frame.width as f64,
            frame.height as f64,
        ))
    }

    fn store_region_selection(&mut self, frame: &CaptureFrame, selection: FrameRect) {
        let scale = if frame.scale > 0.0 { frame.scale } else { 1.0 };
        let logical = specrust_config::RectF::new(
            frame.logical_x + selection.x / scale,
            frame.logical_y + selection.y / scale,
            selection.width / scale,
            selection.height / scale,
        );
        self.remembered_selection = Some(logical);
        if self.settings.general.remember_selection_rect
            == specrust_config::RememberSelectionRect::Always
            && let Ok(settings) = app_config::update_settings(|settings| {
                settings.gui.selection_rect = logical;
            })
        {
            self.settings = settings;
        }
    }

    fn begin_region_overlay_capture(&mut self, policy: AutoCapturePolicy, cx: &mut Context<Self>) {
        let result: Result<CaptureFrame, _> = capture::capture(
            capture::GRAB_REGION,
            policy.include_pointer,
            policy.include_decorations,
            policy.include_shadow,
        );
        let frame = match result {
            Ok(frame) => frame,
            Err(error) => {
                let message = format!("Falha na captura: {error}");
                self.emit_screenshot_failed(&message);
                self.status = None;
                self.error = Some(message);
                self.record_region_pending = false;
                self.record_region_output = None;
                self.show_main_window(cx);
                cx.notify();
                return;
            }
        };
        let displays = cx.displays();
        let screens = capture::runtime_screens(self.platform.is_x11);
        let is_wayland = self.platform.is_wayland && std::env::var_os("WAYLAND_DISPLAY").is_some();
        let specs = region::build_overlay_specs(&frame, &displays, &screens, is_wayland);
        if specs.is_empty() {
            self.apply_captured_frame(frame, policy, true, cx);
            self.show_main_window(cx);
            return;
        }
        let frame = Rc::new(frame);
        let initial = self.remembered_selection_frame(&frame);
        let record_region = self.record_region_pending;
        let record_output = self.record_region_output.clone();
        let session = OverlaySession::new(frame.width, frame.height, frame.rgba.clone());
        session.set_selection(initial);
        let main_app = cx.entity();
        let config = OverlayConfig {
            release_to_capture: self.settings.general.use_release_to_capture,
            light_mask: self.settings.general.use_light_mask_color,
            editor: !record_region,
            record_mode: record_region,
        };
        self.pending_region_capture = Some(PendingRegionCapture {
            frame: frame.clone(),
            policy,
            record_region,
            record_output,
        });
        self.region_overlay_session = Some(session.clone());
        eprintln!(
            "SPECRUST_REGION_OVERLAY windows={} wayland={} frame={}x{} scale={} initial={} release={}",
            specs.len(),
            is_wayland,
            frame.width,
            frame.height,
            frame.scale,
            initial.is_some(),
            config.release_to_capture
        );
        let mut openings = Vec::with_capacity(specs.len());
        for spec in specs {
            let spec_initial = initial.filter(|rect| spec.slice.contains_rect(*rect));
            let options = region::overlay_window_options(&spec, is_wayland);
            let session = session.clone();
            let main_app = main_app.clone();
            eprintln!(
                "SPECRUST_REGION_OVERLAY display={} slice={:.0},{:.0},{:.0},{:.0}",
                spec.display_name, spec.slice.x, spec.slice.y, spec.slice.width, spec.slice.height
            );
            openings.push(cx.open_window(options, move |window, cx| {
                let handle = window.window_handle();
                session.register_window(handle);
                window.on_window_should_close(cx, |_, _| false);
                let overlay = cx.new(|cx| {
                    RegionOverlay::new(spec, config, spec_initial, main_app, session, window, cx)
                });
                let focus = overlay.read(cx).focus_handle().clone();
                window.focus(&focus, cx);
                overlay
            }));
        }
        let main_app = cx.entity();
        cx.spawn(async move |_this, cx| {
            let mut opened = 0usize;
            for opening in openings {
                match opening.await {
                    Ok(_) => opened += 1,
                    Err(error) => {
                        eprintln!("SPECRUST_REGION_OVERLAY error={error}");
                    }
                }
            }
            if opened == 0 {
                main_app.update(cx, |app, cx| app.region_overlay_open_failed(cx));
            }
        })
        .detach();
        cx.notify();
    }

    fn region_overlay_open_failed(&mut self, cx: &mut Context<Self>) {
        if self
            .region_overlay_session
            .as_ref()
            .is_some_and(OverlaySession::is_finished)
        {
            return;
        }
        if let Some(session) = self.region_overlay_session.take()
            && !session.take_windows().is_empty()
        {
            self.region_overlay_session = Some(session);
            return;
        }
        let Some(pending) = self.pending_region_capture.take() else {
            return;
        };
        let frame = (*pending.frame).clone();
        self.apply_captured_frame(frame, pending.policy, true, cx);
        if self.main_window.is_none() {
            self.show_main_window(cx);
        }
        cx.notify();
    }

    fn schedule_region_capture_after_hide(
        &mut self,
        policy: AutoCapturePolicy,
        wait_ms: u64,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity();
        self.pending_policy = Some(policy.clone());
        cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(wait_ms))
                .await;
            entity.update(cx, |app, cx| {
                app.begin_region_overlay_capture(policy, cx);
            });
        })
        .detach();
    }

    pub(crate) fn finish_region_selection(
        &mut self,
        outcome: RegionOutcome,
        cx: &mut Context<Self>,
    ) {
        let annotated = self
            .region_overlay_session
            .as_ref()
            .map(OverlaySession::annotated_rgba);
        if let Some(session) = self.region_overlay_session.take() {
            for handle in session.take_windows() {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        }
        let Some(pending) = self.pending_region_capture.take() else {
            if self.main_window.is_none() {
                self.show_main_window(cx);
            }
            cx.notify();
            return;
        };
        match outcome {
            RegionOutcome::Cancelled => {
                self.record_region_pending = false;
                self.record_region_output = None;
                self.region_pending = false;
                self.error = None;
                self.status = Some("Captura de região cancelada".to_string());
                if self.main_window.is_none() {
                    self.show_main_window(cx);
                }
                cx.notify();
            }
            RegionOutcome::Selected(selection) => {
                self.finish_region_capture(pending, selection, annotated, None, cx);
            }
            RegionOutcome::Finalize(selection, action) => {
                self.finish_region_capture(pending, selection, annotated, Some(action), cx);
            }
        }
    }

    fn finish_region_capture(
        &mut self,
        pending: PendingRegionCapture,
        selection: FrameRect,
        annotated: Option<Vec<u8>>,
        finalize: Option<RegionFinalizeAction>,
        cx: &mut Context<Self>,
    ) {
        let frame = pending.frame.clone();
        let source = annotated.as_deref().unwrap_or(&frame.rgba);
        let Some(crop_bounds) = selection.pixel_crop(frame.width, frame.height) else {
            self.record_region_pending = false;
            self.record_region_output = None;
            self.status = None;
            self.error = Some("Região de recorte vazia".to_string());
            self.show_main_window(cx);
            cx.notify();
            return;
        };
        let Some((cropped, new_width, new_height)) = annotate::crop_rgba(
            source,
            frame.width,
            frame.height,
            crop_bounds.0 as f64,
            crop_bounds.1 as f64,
            crop_bounds.2 as f64,
            crop_bounds.3 as f64,
        ) else {
            self.record_region_pending = false;
            self.record_region_output = None;
            self.status = None;
            self.error = Some("Região de recorte vazia".to_string());
            self.show_main_window(cx);
            cx.notify();
            return;
        };
        match render_image_from_rgba(new_width, new_height, &cropped) {
            Ok(render) => {
                self.store_region_selection(&frame, selection);
                self.image = Some(DisplayedImage {
                    width: new_width,
                    height: new_height,
                    rgba: cropped,
                    render,
                    title: frame.title.clone(),
                });
                self.page = Page::Viewer;
                self.error = None;
                self.ocr_text = None;
                self.ocr_running = false;
                self.history.clear();
                self.history_redo.clear();
                self.drag_start = None;
                self.drag_current = None;
                self.drag_points.clear();
                self.next_marker = 1;
                self.region_pending = false;
                self.editor_tool = EditorTool::None;
                self.current_image_path = None;
                eprintln!(
                    "SPECRUST_MAIN_CAPTURE_RESULT backend={} ok=true width={} height={} scale={} logical={},{} sub_geometries={} screen={} viewer=true output=",
                    frame.backend,
                    new_width,
                    new_height,
                    frame.scale,
                    frame.logical_x,
                    frame.logical_y,
                    frame.sub_geometries_string(),
                    frame.screen.as_deref().unwrap_or("")
                );
                self.status = Some(format!("Região capturada: {}×{} px", new_width, new_height));
                if !pending.record_region {
                    match finalize {
                        None
                        | Some(RegionFinalizeAction::OpenEditor)
                        | Some(RegionFinalizeAction::Record) => {
                            self.apply_capture_policy(pending.policy);
                        }
                        Some(RegionFinalizeAction::Save) => {
                            let mut policy = AutoCapturePolicy::from_settings(&self.settings);
                            policy.save = true;
                            policy.copy_image = false;
                            policy.copy_path = false;
                            policy.explicit_output = pending.policy.explicit_output.clone();
                            policy.no_notify = false;
                            self.apply_capture_policy(policy);
                            if self.error.is_none() && self.settings.gui.quit_after_save_copy_export
                            {
                                self.quit_app(cx);
                                return;
                            }
                        }
                        Some(RegionFinalizeAction::Copy) => {
                            let mut policy = AutoCapturePolicy::from_settings(&self.settings);
                            policy.save = false;
                            policy.copy_image = true;
                            policy.copy_path = false;
                            policy.explicit_output = None;
                            policy.no_notify = false;
                            self.apply_capture_policy(policy);
                            if self.error.is_none() && self.settings.gui.quit_after_save_copy_export
                            {
                                self.quit_app(cx);
                                return;
                            }
                        }
                    }
                    if self.main_window.is_none() {
                        self.show_main_window(cx);
                    }
                } else {
                    self.record_region_pending = false;
                    self.record_region_output = None;
                    let output = pending.record_output;
                    self.begin_recording(
                        RecordingMode::Region,
                        output,
                        None,
                        Some(crop_bounds),
                        cx,
                    );
                    if self.recording.is_none() && self.main_window.is_none() {
                        self.show_main_window(cx);
                    }
                }
            }
            Err(error) => {
                self.record_region_pending = false;
                self.record_region_output = None;
                self.status = None;
                self.error = Some(error);
                self.show_main_window(cx);
            }
        }
        cx.notify();
    }

    fn apply_capture_policy(&mut self, policy: AutoCapturePolicy) {
        if !policy.save && !policy.copy_image && !policy.copy_path {
            return;
        }
        let Some((rgba, width, height)) = self
            .image
            .as_ref()
            .map(|image| (image.rgba.clone(), image.width, image.height))
        else {
            return;
        };
        let settings = self.settings.clone();
        let mut messages = Vec::new();
        let mut saved_path: Option<PathBuf> = None;
        if policy.save {
            match export::save_image(
                &rgba,
                width,
                height,
                &settings,
                policy.explicit_output.as_deref(),
            ) {
                Ok(path) => {
                    if !policy.no_notify {
                        let _ = crate::notifications::notify(
                            "Captura salva",
                            &format!("Salvo em {}", path.display()),
                        );
                    }
                    self.emit_screenshot_taken(&path);
                    self.current_image_path = Some(path.clone());
                    messages.push(format!("Salvo em {}", path.display()));
                    saved_path = Some(path);
                }
                Err(error) => {
                    self.emit_screenshot_failed(&error);
                    self.error = Some(error);
                    return;
                }
            }
        }
        if policy.copy_image {
            match self.clipboard_owner.copy_image(&rgba, width, height) {
                Ok(()) => {
                    if !policy.no_notify {
                        let _ = crate::notifications::notify(
                            "Captura copiada",
                            "Imagem copiada para a área de transferência",
                        );
                    }
                    messages.push("Imagem copiada".to_string());
                }
                Err(error) => {
                    self.error = Some(format!("Falha ao copiar imagem: {error}"));
                }
            }
        }
        if policy.copy_path {
            match &saved_path {
                Some(path) => {
                    let text = path.to_string_lossy().into_owned();
                    match self.clipboard_owner.copy_text(&text) {
                        Ok(()) => messages.push(format!("Caminho copiado: {text}")),
                        Err(error) => {
                            self.error = Some(format!("Falha ao copiar caminho: {error}"));
                        }
                    }
                }
                None => {
                    self.error = Some(
                        "Não há caminho salvo para copiar (salve a imagem primeiro)".to_string(),
                    );
                }
            }
        }
        if self.error.is_none() && !messages.is_empty() {
            self.status = Some(messages.join(" • "));
        }
    }

    fn start_record_region(&mut self, output: Option<String>, cx: &mut Context<Self>) {
        if recording_start_disposition(
            self.recording.is_some(),
            self.recording_finalizing,
            self.record_region_pending,
        ) == RecordingStartDisposition::Rollback
        {
            self.ipc_actor.rollback_recording_start();
            cx.notify();
            return;
        }
        self.record_region_output = output;
        self.record_region_pending = true;
        let policy = AutoCapturePolicy::from_settings(&self.settings);
        self.pending_policy = Some(policy.clone());
        if self.region_overlay_enabled(cx) {
            self.begin_region_overlay_capture(policy, cx);
        } else {
            self.do_capture(capture::GRAB_REGION, cx);
            if self.error.is_some() || self.image.is_none() {
                self.record_region_pending = false;
                self.record_region_output = None;
                self.ipc_actor.rollback_recording_start();
                cx.notify();
            }
        }
    }

    fn on_record_region(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            self.stop_recording(cx);
        } else if self.recording_finalizing {
            self.status = Some("Aguarde a gravação finalizar…".to_string());
            cx.notify();
        } else if self.region_overlay_enabled(cx) {
            if self.recording.is_some() || self.recording_finalizing || self.record_region_pending {
                return;
            }
            window.remove_window();
            self.main_window = None;
            self.record_region_pending = true;
            self.record_region_output = None;
            let policy = AutoCapturePolicy::from_settings(&self.settings);
            self.schedule_region_capture_after_hide(policy, 150, cx);
        } else {
            self.start_record_region(None, cx);
            cx.notify();
        }
    }

    fn on_record_window(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            self.stop_recording(cx);
        } else if self.recording_finalizing {
            self.status = Some("Aguarde a gravação finalizar…".to_string());
            cx.notify();
        } else {
            self.begin_recording(RecordingMode::Window, None, None, None, cx);
            cx.notify();
        }
    }

    fn begin_recording(
        &mut self,
        mode: RecordingMode,
        output: Option<String>,
        pointer_override: Option<bool>,
        crop: Option<(u32, u32, u32, u32)>,
        cx: &mut Context<Self>,
    ) {
        if recording_start_disposition(
            self.recording.is_some(),
            self.recording_finalizing,
            self.record_region_pending,
        ) == RecordingStartDisposition::Rollback
        {
            self.ipc_actor.rollback_recording_start();
            cx.notify();
            return;
        }
        let (output_path, format) =
            match record::resolve_video_output(&self.settings, output.as_deref()) {
                Ok(resolved) => resolved,
                Err(error) => {
                    self.record_region_pending = false;
                    self.record_region_output = None;
                    self.ipc_actor.rollback_recording_start();
                    self.status = None;
                    self.error = Some(format!("Falha ao preparar gravação: {error}"));
                    cx.notify();
                    return;
                }
            };
        let config = RecordConfig {
            mode,
            output_path: output_path.clone(),
            crop,
            format,
            fps: DEFAULT_FPS,
            include_pointer: pointer_override.unwrap_or(self.settings.gui.video_include_pointer),
            include_decorations: true,
            include_shadow: true,
            record_system_audio: self.settings.gui.video_record_system_audio,
            record_microphone: self.settings.gui.video_record_microphone,
        };
        match record::start_recording(config) {
            Ok(handle) => {
                self.recording = Some(handle);
                self.record_region_pending = false;
                self.record_region_output = None;
                self.ipc_actor.confirm_recording_started(mode);
                self.set_tray_recording(true);
                self.error = None;
                self.status = Some(format!("Gravando em {}…", output_path.display()));
                eprintln!(
                    "SPECRUST_RECORD_STARTED mode={} output={}",
                    Self::recording_mode_name(mode),
                    output_path.display()
                );
                // A janela do app não pode aparecer na gravação.
                self.close_main_window(cx);
                let _ = crate::notifications::notify(
                    "Gravação iniciada",
                    &format!("Gravando em {}", output_path.display()),
                );
            }
            Err(error) => {
                self.record_region_pending = false;
                self.record_region_output = None;
                self.ipc_actor.rollback_recording_start();
                self.status = None;
                self.error = Some(format!("Falha ao iniciar gravação: {error}"));
                eprintln!("SPECRUST_RECORD_ERROR error={error}");
                cx.notify();
            }
        }
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.recording.take() else {
            self.ipc_actor.rollback_recording_start();
            return;
        };
        self.recording_finalizing = true;
        self.status = Some("Finalizando gravação…".to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { handle.stop_and_wait() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.recording_finalizing = false;
                app.ipc_actor.recording_finished();
                match result {
                    Ok(path) => {
                        app.error = None;
                        app.set_tray_recording(false);
                        app.emit_recording_taken(&path);
                        app.status = Some(format!("Vídeo salvo em {}", path.display()));
                        eprintln!("SPECRUST_RECORD_SAVED path={}", path.display());
                        let _ = crate::notifications::notify(
                            "Gravação salva",
                            &format!("Salvo em {}", path.display()),
                        );
                    }
                    Err(error) => {
                        app.set_tray_recording(false);
                        app.emit_recording_failed(&error);
                        app.status = None;
                        app.error = Some(format!("Falha ao finalizar gravação: {error}"));
                        eprintln!("SPECRUST_RECORD_FAILED error={error}");
                    }
                }
                if app.quit_after_recording {
                    app.quit_after_recording = false;
                    app.quit_app(cx);
                    return;
                }
                if app.main_window.is_none() {
                    app.show_main_window(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn on_toggle_recording(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.recording.is_some() {
            self.stop_recording(cx);
        } else if self.recording_finalizing {
            self.status = Some("Aguarde a gravação finalizar…".to_string());
            cx.notify();
        } else {
            self.begin_recording(RecordingMode::Screen, None, None, None, cx);
            cx.notify();
        }
    }

    fn schedule_capture(
        &mut self,
        grab_mode: i32,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let delay_ms = (self.settings.gui.capture_delay.max(0.0) * 1000.0).round() as u64;
        if grab_mode == capture::GRAB_REGION && self.region_overlay_enabled(cx) {
            if let Some(window) = window {
                window.remove_window();
            } else {
                self.close_main_window(cx);
            }
            self.main_window = None;
            self.record_region_pending = false;
            self.record_region_output = None;
            let policy = AutoCapturePolicy::from_settings(&self.settings);
            let wait_ms = delay_ms.saturating_add(150);
            if delay_ms > 0 {
                self.status = Some(format!("Captura em {:.1}s…", delay_ms as f64 / 1000.0));
            }
            self.schedule_region_capture_after_hide(policy, wait_ms, cx);
            return;
        }
        if delay_ms == 0 {
            self.do_capture(grab_mode, cx);
            cx.notify();
            return;
        }
        self.error = None;
        self.status = Some(format!("Captura em {:.1}s…", delay_ms as f64 / 1000.0));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay_ms))
                .await;
            let _ = this.update(cx, |app: &mut SpecRustApp, cx| {
                app.do_capture(grab_mode, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn on_capture(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mode = grab_mode_for_capture_mode(self.settings.gui.capture_mode);
        self.schedule_capture(mode, Some(window), cx);
    }

    fn on_capture_fullscreen(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.schedule_capture(capture::GRAB_ALL_SCREENS, None, cx);
    }

    fn on_capture_region(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.schedule_capture(capture::GRAB_REGION, Some(window), cx);
    }

    fn on_open_settings(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Settings;
        cx.notify();
    }

    fn on_back(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.page = if self.image.is_some() {
            Page::Viewer
        } else {
            Page::Launch
        };
        cx.notify();
    }

    fn on_close_viewer(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.image = None;
        self.page = Page::Launch;
        self.status = None;
        self.error = None;
        self.ocr_text = None;
        self.ocr_running = false;
        self.editor_tool = EditorTool::None;
        self.drag_start = None;
        self.drag_current = None;
        self.drag_points.clear();
        self.history.clear();
        self.history_redo.clear();
        self.record_region_pending = false;
        self.record_region_output = None;
        self.current_image_path = None;
        self.next_marker = 1;
        cx.notify();
    }

    fn select_editor_tool(&mut self, tool: EditorTool) {
        self.editor_tool = if self.editor_tool == tool {
            EditorTool::None
        } else {
            tool
        };
        if self.editor_tool != EditorTool::Crop {
            self.region_pending = false;
            if self.record_region_pending {
                self.record_region_pending = false;
                self.record_region_output = None;
            }
        }
        self.drag_start = None;
        self.drag_current = None;
        self.drag_points.clear();
    }

    fn apply_settings_update(
        &mut self,
        mutate: impl FnOnce(&mut Settings),
        success_message: String,
        cx: &mut Context<Self>,
    ) {
        match app_config::update_settings(mutate) {
            Ok(settings) => {
                self.settings = settings;
                self.error = None;
                self.status = Some(success_message);
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao salvar configuração: {error}"));
            }
        }
        cx.notify();
    }

    fn on_cycle_capture_mode(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = next_capture_mode(self.settings.gui.capture_mode);
        self.apply_settings_update(
            |settings| settings.gui.capture_mode = next,
            format!("Modo de captura: {}", capture_mode_label(next)),
            cx,
        );
    }

    fn on_cycle_image_format(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = next_image_format(&self.settings.image_save.preferred_image_format);
        self.apply_settings_update(
            |settings| settings.image_save.preferred_image_format = next.to_string(),
            format!("Formato preferido: {next}"),
            cx,
        );
    }

    fn on_edit_shortcut(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((action_id, label)) = self
            .shortcut_editor
            .entries()
            .get(index)
            .map(|entry| (entry.id, entry.label))
        else {
            return;
        };
        let current = format_key_sequence_list(self.shortcut_editor.keys(action_id));
        match request_shortcut_text(label, &current) {
            Ok(Some(text)) => match parse_key_sequence_list(&text) {
                Ok(keys) => {
                    let display = format_key_sequence_list(&keys);
                    self.shortcut_editor.set_keys(action_id, keys);
                    self.error = None;
                    self.status = Some(if display.is_empty() {
                        format!("Atalho removido: {label}")
                    } else {
                        format!("Atalho pendente: {label} = {display}")
                    });
                }
                Err(error) => {
                    self.status = None;
                    self.error = Some(format!("Sequência de atalho inválida: {error}"));
                }
            },
            Ok(None) => {}
            Err(error) => {
                self.status = None;
                self.error = Some(error);
            }
        }
        cx.notify();
    }

    fn on_apply_shortcuts(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let changes = self.shortcut_editor.saved_changes();
        if changes.is_empty() {
            self.status = Some("Nenhuma alteração de atalho pendente".to_string());
            self.error = None;
            cx.notify();
            return;
        }
        match KGlobalAccelClient::connect() {
            Ok(mut client) => {
                client.set_wayland(self.platform.is_wayland);
                for (id, keys) in &changes {
                    if let Err(error) = client.set_shortcut_keys(*id, keys, ACTIVE_SHORTCUT_FLAGS) {
                        self.status = None;
                        self.error = Some(format!("Falha ao aplicar atalhos: {error}"));
                        cx.notify();
                        return;
                    }
                }
                self.shortcut_editor.commit();
                self.error = None;
                self.status = Some(format!("{} atalho(s) aplicado(s)", changes.len()));
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("KGlobalAccel indisponível: {error}"));
            }
        }
        cx.notify();
    }

    fn on_restore_default_shortcuts(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shortcut_editor.restore_defaults();
        self.error = None;
        self.status = Some("Atalhos padrão restaurados (pendente: clique em Aplicar)".to_string());
        cx.notify();
    }

    fn edit_setting_text(&mut self, kind: SettingTextKind, cx: &mut Context<Self>) {
        let (title, prompt, current) = match kind {
            SettingTextKind::ImageSaveLocation => (
                "Local de salvamento",
                "Diretório ou URL file:// para salvar imagens:",
                self.settings.image_save.image_save_location.clone(),
            ),
            SettingTextKind::ImageFilenameTemplate => (
                "Template de nome de imagem",
                "Template (ex.: Screenshot_<yyyy><MM><dd>_<HH><mm><ss>):",
                self.settings.image_save.image_filename_template.clone(),
            ),
            SettingTextKind::VideoSaveLocation => (
                "Local de gravação",
                "Diretório ou URL file:// para salvar vídeos:",
                self.settings.video_save.video_save_location.clone(),
            ),
            SettingTextKind::VideoFilenameTemplate => (
                "Template de nome de vídeo",
                "Template (ex.: Screencast_<yyyy><MM><dd>_<HH><mm><ss>):",
                self.settings.video_save.video_filename_template.clone(),
            ),
        };
        match request_setting_text(title, prompt, &current) {
            Ok(Some(value)) if !value.is_empty() => {
                let normalized = if value.starts_with('/') {
                    format!("file://{}/", value.trim_end_matches('/'))
                } else {
                    value
                };
                self.apply_settings_update(
                    |settings| match kind {
                        SettingTextKind::ImageSaveLocation => {
                            settings.image_save.image_save_location = normalized.clone()
                        }
                        SettingTextKind::ImageFilenameTemplate => {
                            settings.image_save.image_filename_template = normalized.clone()
                        }
                        SettingTextKind::VideoSaveLocation => {
                            settings.video_save.video_save_location = normalized.clone()
                        }
                        SettingTextKind::VideoFilenameTemplate => {
                            settings.video_save.video_filename_template = normalized.clone()
                        }
                    },
                    format!("{title}: {normalized}"),
                    cx,
                );
            }
            Ok(Some(_)) => {
                self.error = Some("Valor vazio não permitido".to_string());
                cx.notify();
            }
            Ok(None) => {}
            Err(error) => {
                self.status = None;
                self.error = Some(error);
                cx.notify();
            }
        }
    }

    fn on_edit_image_save_location(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_setting_text(SettingTextKind::ImageSaveLocation, cx);
    }

    fn on_edit_image_template(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.edit_setting_text(SettingTextKind::ImageFilenameTemplate, cx);
    }

    fn on_edit_video_save_location(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_setting_text(SettingTextKind::VideoSaveLocation, cx);
    }

    fn on_edit_video_template(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.edit_setting_text(SettingTextKind::VideoFilenameTemplate, cx);
    }

    fn on_cycle_compression_quality(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = next_compression_quality(self.settings.image_save.image_compression_quality);
        self.apply_settings_update(
            |settings| settings.image_save.image_compression_quality = next,
            format!("Qualidade de compressão: {next}"),
            cx,
        );
    }

    fn on_cycle_capture_delay(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = next_capture_delay(self.settings.gui.capture_delay);
        self.apply_settings_update(
            |settings| settings.gui.capture_delay = next,
            format!("Atraso de captura: {next:.1}s"),
            cx,
        );
    }

    fn on_cycle_video_format(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = next_video_format(self.settings.video_save.preferred_video_format);
        self.apply_settings_update(
            |settings| settings.video_save.preferred_video_format = next,
            format!("Formato de vídeo: {}", video_format_label(next)),
            cx,
        );
    }

    fn on_toggle_setting(
        &mut self,
        toggle: SettingToggle,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = match toggle {
            SettingToggle::AutoSaveImage => !self.settings.general.auto_save_image,
            SettingToggle::CloseAfterOcr => !self.settings.general.close_after_ocr,
            SettingToggle::IncludePointer => !self.settings.gui.include_pointer,
            SettingToggle::IncludeDecorations => !self.settings.gui.include_decorations,
            SettingToggle::IncludeShadow => !self.settings.gui.include_shadow,
            SettingToggle::ReleaseToCapture => !self.settings.general.use_release_to_capture,
            SettingToggle::LightMaskColor => !self.settings.general.use_light_mask_color,
            SettingToggle::QuitAfterSave => !self.settings.gui.quit_after_save_copy_export,
            SettingToggle::VideoSystemAudio => !self.settings.gui.video_record_system_audio,
            SettingToggle::VideoMicrophone => !self.settings.gui.video_record_microphone,
            SettingToggle::VideoIncludePointer => !self.settings.gui.video_include_pointer,
        };
        self.apply_settings_update(
            |settings| match toggle {
                SettingToggle::AutoSaveImage => settings.general.auto_save_image = value,
                SettingToggle::CloseAfterOcr => settings.general.close_after_ocr = value,
                SettingToggle::IncludePointer => settings.gui.include_pointer = value,
                SettingToggle::IncludeDecorations => settings.gui.include_decorations = value,
                SettingToggle::IncludeShadow => settings.gui.include_shadow = value,
                SettingToggle::ReleaseToCapture => settings.general.use_release_to_capture = value,
                SettingToggle::LightMaskColor => settings.general.use_light_mask_color = value,
                SettingToggle::QuitAfterSave => settings.gui.quit_after_save_copy_export = value,
                SettingToggle::VideoSystemAudio => settings.gui.video_record_system_audio = value,
                SettingToggle::VideoMicrophone => settings.gui.video_record_microphone = value,
                SettingToggle::VideoIncludePointer => settings.gui.video_include_pointer = value,
            },
            format!(
                "{}: {}",
                toggle.label(),
                if value { "ativado" } else { "desativado" }
            ),
            cx,
        );
    }

    fn on_toggle_ocr_language(
        &mut self,
        language: String,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.settings.general.ocr_languages.clone();
        let mut languages = current.clone();
        if let Some(index) = languages.iter().position(|code| code == &language) {
            if languages.len() > 1 {
                languages.remove(index);
            }
        } else if languages.len() < specrust_ocr::MAX_OCR_LANGUAGES {
            languages.push(language);
        }
        let available = if self.ocr_available.is_empty() {
            current.clone()
        } else {
            self.ocr_available.clone()
        };
        let validated = specrust_ocr::validate_languages(&languages, &available);
        let final_languages = if validated.is_empty() {
            current
        } else {
            validated
        };
        self.apply_settings_update(
            |settings| settings.general.ocr_languages = final_languages.clone(),
            format!("Idiomas OCR: {}", final_languages.join(", ")),
            cx,
        );
    }

    fn on_editor_tool_click(
        &mut self,
        tool: EditorTool,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_editor_tool(tool);
        cx.notify();
    }

    fn on_editor_undo(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.history.pop() {
            if let Some(current) = self.image.take() {
                self.history_redo.push(current);
                if self.history_redo.len() > 20 {
                    self.history_redo.remove(0);
                }
            }
            self.image = Some(previous);
            self.ocr_text = None;
            self.error = None;
            self.status = Some("Alteração desfeita".to_string());
        } else {
            self.status = Some("Nada para desfazer".to_string());
        }
        self.drag_start = None;
        self.drag_current = None;
        self.drag_points.clear();
        cx.notify();
    }

    fn on_editor_redo(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.history_redo.pop() {
            if let Some(current) = self.image.take() {
                self.history.push(current);
                if self.history.len() > 20 {
                    self.history.remove(0);
                }
            }
            self.image = Some(next);
            self.ocr_text = None;
            self.error = None;
            self.status = Some("Alteração refeita".to_string());
        } else {
            self.status = Some("Nada para refazer".to_string());
        }
        self.drag_start = None;
        self.drag_current = None;
        self.drag_points.clear();
        cx.notify();
    }

    fn editor_color(&self, alpha: u8) -> [u8; 4] {
        let index = self
            .editor_color_index
            .min(region::TOOL_COLORS.len().saturating_sub(1));
        region::color_rgba(region::TOOL_COLORS[index], alpha)
    }

    fn editor_tool_options(&self) -> region::ToolOptions {
        match self.editor_tool {
            EditorTool::None | EditorTool::Crop => region::ToolOptions::None,
            EditorTool::Rectangle
            | EditorTool::Ellipse
            | EditorTool::Line
            | EditorTool::Arrow
            | EditorTool::Highlighter
            | EditorTool::Freehand => region::ToolOptions::Stroke,
            EditorTool::Blur | EditorTool::Pixelate => region::ToolOptions::Effect,
            EditorTool::Text => region::ToolOptions::Text,
            EditorTool::Number => region::ToolOptions::Number,
        }
    }

    fn editor_adjust_stroke(&mut self, delta: i32, cx: &mut Context<Self>) {
        let current = self.editor_stroke_width as i32;
        self.editor_stroke_width = (current + delta).clamp(
            region::STROKE_WIDTH_MIN as i32,
            region::STROKE_WIDTH_MAX as i32,
        ) as u32;
        cx.notify();
    }

    fn editor_adjust_strength(&mut self, delta: i32, cx: &mut Context<Self>) {
        let current = self.editor_strength as i32;
        self.editor_strength = (current + delta)
            .clamp(region::STRENGTH_MIN as i32, region::STRENGTH_MAX as i32)
            as u32;
        cx.notify();
    }

    fn editor_adjust_marker(&mut self, delta: i32, cx: &mut Context<Self>) {
        let current = self.next_marker.clamp(1, 999) as i32;
        self.next_marker =
            (current + delta).clamp(region::MARKER_MIN as i32, region::MARKER_MAX as i32) as u32;
        cx.notify();
    }

    fn editor_select_color(&mut self, index: usize, cx: &mut Context<Self>) {
        self.editor_color_index = index.min(region::TOOL_COLORS.len().saturating_sub(1));
        cx.notify();
    }

    fn push_history(&mut self) {
        if let Some(image) = self.image.as_ref() {
            self.history.push(image.clone());
            if self.history.len() > 20 {
                self.history.remove(0);
            }
        }
        self.history_redo.clear();
    }

    fn on_stage_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left || self.editor_tool == EditorTool::None {
            return;
        }
        let Some(image) = self.image.as_ref() else {
            return;
        };
        let Some(stage) = self.stage_bounds.get() else {
            return;
        };
        let Some(image_point) = window_to_image(event.position, stage, image.width, image.height)
        else {
            return;
        };
        if self.editor_tool == EditorTool::Text {
            match request_annotation_text() {
                Ok(Some(text)) => self.place_text(&text, image_point),
                Ok(None) => {}
                Err(error) => {
                    self.status = None;
                    self.error = Some(error);
                }
            }
            cx.notify();
            return;
        }
        if self.editor_tool == EditorTool::Number {
            self.place_number(image_point);
            cx.notify();
            return;
        }
        self.drag_start = Some(image_point);
        self.drag_current = Some(image_point);
        self.drag_points.clear();
        self.drag_points.push(image_point);
        cx.notify();
    }

    fn on_stage_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag_start.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let Some(image) = self.image.as_ref() else {
            return;
        };
        let Some(stage) = self.stage_bounds.get() else {
            return;
        };
        if let Some(image_point) = window_to_image(event.position, stage, image.width, image.height)
        {
            self.drag_current = Some(image_point);
            if self.editor_tool == EditorTool::Freehand {
                let should_push = self.drag_points.last().is_none_or(|last| {
                    let dx = image_point.0 - last.0;
                    let dy = image_point.1 - last.1;
                    dx * dx + dy * dy >= 4.0
                });
                if should_push {
                    self.drag_points.push(image_point);
                }
            }
            cx.notify();
        }
    }

    fn on_stage_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left || self.drag_start.is_none() {
            return;
        }
        if let (Some(image), Some(stage)) = (self.image.as_ref(), self.stage_bounds.get())
            && let Some(image_point) =
                window_to_image(event.position, stage, image.width, image.height)
        {
            self.drag_current = Some(image_point);
        }
        self.commit_editor_drag(cx);
        cx.notify();
    }

    fn place_text(&mut self, text: &str, point: (f64, f64)) {
        let Some((width, height, title, mut rgba)) = self.image.as_ref().map(|image| {
            (
                image.width,
                image.height,
                image.title.clone(),
                image.rgba.clone(),
            )
        }) else {
            return;
        };
        let color = self.editor_color(255);
        let font_size = region::tool_text_size(self.editor_stroke_width as f64);
        match annotate::draw_text(&mut rgba, width, height, point, text, color, font_size) {
            Ok(()) => match render_image_from_rgba(width, height, &rgba) {
                Ok(render) => {
                    self.push_history();
                    self.image = Some(DisplayedImage {
                        width,
                        height,
                        rgba,
                        render,
                        title,
                    });
                    self.ocr_text = None;
                    self.error = None;
                    self.status = Some("Texto adicionado".to_string());
                }
                Err(error) => self.error = Some(error),
            },
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao desenhar texto: {error}"));
            }
        }
    }

    fn place_number(&mut self, point: (f64, f64)) {
        let number = self.next_marker.max(1);
        let Some((width, height, title, mut rgba)) = self.image.as_ref().map(|image| {
            (
                image.width,
                image.height,
                image.title.clone(),
                image.rgba.clone(),
            )
        }) else {
            return;
        };
        match annotate::draw_number_marker(
            &mut rgba,
            width,
            height,
            point,
            number,
            self.editor_stroke_width as f64,
        ) {
            Ok(()) => match render_image_from_rgba(width, height, &rgba) {
                Ok(render) => {
                    self.push_history();
                    self.image = Some(DisplayedImage {
                        width,
                        height,
                        rgba,
                        render,
                        title,
                    });
                    self.ocr_text = None;
                    self.error = None;
                    self.next_marker = number.saturating_add(1);
                    self.status = Some(format!("Marcador {number} adicionado"));
                }
                Err(error) => self.error = Some(error),
            },
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao desenhar marcador: {error}"));
            }
        }
    }

    fn commit_editor_drag(&mut self, cx: &mut Context<Self>) {
        let points = std::mem::take(&mut self.drag_points);
        let (Some(start), Some(end)) = (self.drag_start.take(), self.drag_current.take()) else {
            return;
        };
        let tool = self.editor_tool;
        if tool == EditorTool::None {
            return;
        }
        if tool != EditorTool::Freehand
            && (end.0 - start.0).abs() < 1.0
            && (end.1 - start.1).abs() < 1.0
        {
            return;
        }
        let Some((width, height, title, current_rgba)) = self.image.as_ref().map(|image| {
            (
                image.width,
                image.height,
                image.title.clone(),
                image.rgba.clone(),
            )
        }) else {
            return;
        };
        if tool == EditorTool::Freehand {
            if points.len() < 2 {
                return;
            }
            let mut rgba = current_rgba;
            annotate::draw_polyline(
                &mut rgba,
                width,
                height,
                &points,
                self.editor_color(255),
                self.editor_stroke_width as f64,
            );
            match render_image_from_rgba(width, height, &rgba) {
                Ok(render) => {
                    self.push_history();
                    self.image = Some(DisplayedImage {
                        width,
                        height,
                        rgba,
                        render,
                        title,
                    });
                    self.ocr_text = None;
                    self.error = None;
                    self.status = Some(format!("Anotação aplicada: {}", tool.label()));
                }
                Err(error) => self.error = Some(error),
            }
            return;
        }
        if tool == EditorTool::Crop {
            let (x, y, region_width, region_height) = annotate::normalize_drag(start, end);
            let crop_bounds =
                annotate::crop_rect_bounds(width, height, x, y, region_width, region_height);
            let Some((cropped, new_width, new_height)) = annotate::crop_rgba(
                &current_rgba,
                width,
                height,
                x,
                y,
                region_width,
                region_height,
            ) else {
                self.error = Some("Região de recorte vazia".to_string());
                return;
            };
            match render_image_from_rgba(new_width, new_height, &cropped) {
                Ok(render) => {
                    self.push_history();
                    self.image = Some(DisplayedImage {
                        width: new_width,
                        height: new_height,
                        rgba: cropped,
                        render,
                        title,
                    });
                    self.ocr_text = None;
                    self.error = None;
                    if self.region_pending {
                        self.region_pending = false;
                        self.editor_tool = EditorTool::None;
                        self.status = Some(format!("Região capturada: {new_width}×{new_height}"));
                    } else {
                        self.status = Some(format!("Recortado para {new_width}×{new_height}"));
                    }
                    if self.record_region_pending {
                        self.record_region_pending = false;
                        let output = self.record_region_output.take();
                        if let Some(bounds) = crop_bounds {
                            self.begin_recording(
                                RecordingMode::Region,
                                output,
                                None,
                                Some(bounds),
                                cx,
                            );
                        }
                    }
                }
                Err(error) => self.error = Some(error),
            }
            return;
        }
        let Some(shape) = tool.shape() else {
            return;
        };
        let mut rgba = current_rgba;
        let alpha = if tool == EditorTool::Highlighter {
            120
        } else {
            255
        };
        let stroke = self.editor_stroke_width as f64
            * if tool == EditorTool::Highlighter {
                4.0
            } else {
                1.0
            };
        annotate::apply_shape_styled_with_effect(
            &mut rgba,
            width,
            height,
            shape,
            start,
            end,
            self.editor_color(alpha),
            stroke,
            self.editor_strength + 3,
            self.editor_strength * 2 + 2,
        );
        match render_image_from_rgba(width, height, &rgba) {
            Ok(render) => {
                self.push_history();
                self.image = Some(DisplayedImage {
                    width,
                    height,
                    rgba,
                    render,
                    title,
                });
                self.ocr_text = None;
                self.error = None;
                self.status = Some(format!("Anotação aplicada: {}", tool.label()));
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn on_run_ocr(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.ocr_running {
            return;
        }
        let Some(image) = self.image.as_ref() else {
            self.error = Some("Nenhuma imagem para OCR".to_string());
            cx.notify();
            return;
        };
        let rgba = image.rgba.clone();
        let width = image.width;
        let height = image.height;
        let languages = self.settings.general.ocr_languages.clone();
        self.ocr_running = true;
        self.ocr_text = None;
        self.error = None;
        self.status = Some(format!(
            "Executando OCR (idiomas: {})…",
            languages.join(", ")
        ));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::ocr::recognize_rgba(&rgba, width, height, &languages) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.ocr_running = false;
                match result {
                    Ok((text, active)) => {
                        app.error = None;
                        if text.is_empty() {
                            app.ocr_text = Some(String::new());
                            app.status =
                                Some(format!("OCR ({}) não reconheceu texto", active.join("+")));
                        } else {
                            let copied = app.clipboard_owner.copy_text(&text).is_ok();
                            app.ocr_text = Some(text.clone());
                            app.status = Some(if copied {
                                format!("OCR concluído ({}) • texto copiado", active.join("+"))
                            } else {
                                format!("OCR concluído ({})", active.join("+"))
                            });
                            let preview: String = text.chars().take(120).collect();
                            let _ = crate::notifications::notify("OCR concluído", preview.trim());
                            if app.settings.general.close_after_ocr {
                                app.quit_app(cx);
                                return;
                            }
                        }
                    }
                    Err(error) => {
                        app.ocr_text = None;
                        app.status = None;
                        app.error = Some(format!("Falha no OCR: {error}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn on_copy_ocr(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.ocr_text.clone() else {
            return;
        };
        if text.is_empty() {
            self.error = Some("Nenhum texto reconhecido para copiar".to_string());
            cx.notify();
            return;
        }
        match self.clipboard_owner.copy_text(&text) {
            Ok(()) => {
                self.error = None;
                self.status = Some("Texto do OCR copiado".to_string());
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao copiar texto: {error}"));
            }
        }
        cx.notify();
    }

    fn on_open_ocr_text(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.ocr_text.clone() else {
            return;
        };
        if text.is_empty() {
            self.error = Some("Nenhum texto reconhecido para abrir".to_string());
            cx.notify();
            return;
        }
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "specrust_ocr_{}_{}.txt",
            std::process::id(),
            timestamp
        ));
        match std::fs::write(&path, &text) {
            Ok(()) => match std::process::Command::new("xdg-open")
                .arg(&path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(_) => {
                    self.error = None;
                    self.status = Some(format!("Texto salvo em {}", path.display()));
                }
                Err(error) => {
                    self.status = None;
                    self.error = Some(format!(
                        "Texto salvo em {} (falha ao abrir editor: {error})",
                        path.display()
                    ));
                }
            },
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao gravar texto do OCR: {error}"));
            }
        }
        cx.notify();
    }

    fn on_close_ocr(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.ocr_text = None;
        cx.notify();
    }

    fn ocr_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.ocr_text.clone().unwrap_or_default();
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(if self.ocr_running {
                        "OCR em andamento…"
                    } else {
                        "Texto reconhecido (OCR)"
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .id("ocr-copy")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x1f7ea8))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x1a6b8f)))
                            .on_click(cx.listener(Self::on_copy_ocr))
                            .child("Copiar texto"),
                    )
                    .child(
                        div()
                            .id("ocr-open-editor")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x292c30))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x363b40)))
                            .on_click(cx.listener(Self::on_open_ocr_text))
                            .child("Abrir em editor"),
                    )
                    .child(
                        div()
                            .id("ocr-close")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x292c30))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x363b40)))
                            .on_click(cx.listener(Self::on_close_ocr))
                            .child("Fechar"),
                    ),
            );
        let body_text = if self.ocr_running {
            "Aguardando o Tesseract…".to_string()
        } else if text.is_empty() {
            "Nenhum texto reconhecido.".to_string()
        } else {
            text
        };
        div()
            .w_full()
            .max_h(px(190.0))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .bg(rgb(0x202326))
            .border_t_1()
            .border_color(rgb(0x3a3f45))
            .child(header)
            .child(
                div()
                    .id("ocr-text")
                    .flex_1()
                    .overflow_y_scroll()
                    .text_sm()
                    .text_color(rgb(0xfcfcfc))
                    .child(body_text),
            )
    }

    fn on_save(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(image) = self.image.as_ref() else {
            self.error = Some("Nenhuma imagem para salvar".to_string());
            cx.notify();
            return;
        };
        let explicit = match save_target_for(self.current_image_path.as_deref(), &self.settings) {
            Ok(SaveTarget::Overwrite(path)) => Some(path),
            Ok(SaveTarget::Autosave) => None,
            Err(error) => {
                self.status = None;
                self.error = Some(error);
                cx.notify();
                return;
            }
        };
        match export::save_image(
            &image.rgba,
            image.width,
            image.height,
            &self.settings,
            explicit.as_deref(),
        ) {
            Ok(path) => {
                self.finish_save(&path, false, cx);
            }
            Err(error) => {
                self.status = None;
                self.error = Some(error);
            }
        }
        cx.notify();
    }

    fn on_save_as(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((rgba, width, height)) = self
            .image
            .as_ref()
            .map(|image| (image.rgba.clone(), image.width, image.height))
        else {
            self.error = Some("Nenhuma imagem para salvar".to_string());
            cx.notify();
            return;
        };
        let suggested = self
            .current_image_path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Screenshot.png".to_string());
        let options = crate::dialogs::image_save_dialog_options(
            Some(&suggested),
            crate::dialogs::dialog_current_folder(&self.settings),
        );
        let handles = crate::dialogs::raw_window_handles(window);
        self.status = Some("Abrindo diálogo Salvar como…".to_string());
        self.error = None;
        cx.notify();
        let (tx, rx) = mpsc::channel();
        crate::dialogs::dispatch_save_as_choice(
            move || {
                let identifier = handles
                    .as_ref()
                    .and_then(crate::dialogs::window_identifier_from_raw);
                crate::dialogs::save_file_dialog_with(&options, identifier)
            },
            move |result| {
                let _ = tx.send(result);
            },
        );
        cx.spawn(async move |this, cx| {
            let outcome = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(TryRecvError::Disconnected) => {
                        break Err("diálogo Salvar como encerrou sem resposta".to_string());
                    }
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(40))
                            .await;
                    }
                }
            };
            let _ = this.update(cx, |app, cx| {
                app.complete_save_as(outcome, rgba, width, height, cx)
            });
        })
        .detach();
    }

    fn complete_save_as(
        &mut self,
        outcome: Result<Option<PathBuf>, String>,
        rgba: Vec<u8>,
        width: u32,
        height: u32,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            Ok(Some(chosen)) => {
                let path = export::ensure_image_extension(&chosen, &self.settings);
                match export::save_image(&rgba, width, height, &self.settings, Some(&path)) {
                    Ok(saved) => self.finish_save(&saved, true, cx),
                    Err(error) => {
                        self.status = None;
                        self.error = Some(error);
                    }
                }
            }
            Ok(None) => {
                self.status = Some("Salvar como cancelado".to_string());
                self.error = None;
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha no diálogo Salvar como: {error}"));
            }
        }
        cx.notify();
    }

    fn finish_save(&mut self, path: &Path, save_as: bool, cx: &mut Context<Self>) {
        let _ =
            crate::notifications::notify("Captura salva", &format!("Salvo em {}", path.display()));
        self.emit_screenshot_taken(path);
        self.current_image_path = Some(path.to_path_buf());
        self.status = Some(format!("Salvo em {}", path.display()));
        self.error = None;
        match crate::config::record_save_location(path, save_as) {
            Ok(settings) => {
                self.settings.image_save.last_image_save_location =
                    settings.image_save.last_image_save_location;
                if save_as {
                    self.settings.image_save.last_image_save_as_location =
                        settings.image_save.last_image_save_as_location;
                }
            }
            Err(error) => {
                self.error = Some(format!(
                    "Salvo em {}; falha ao lembrar o local: {error}",
                    path.display()
                ));
            }
        }
        if self.error.is_none() && self.settings.gui.quit_after_save_copy_export {
            self.quit_app(cx);
        }
    }

    fn on_copy_path(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.current_image_path.clone() else {
            self.error = Some("Salve ou abra uma imagem para copiar o caminho".to_string());
            cx.notify();
            return;
        };
        let text = path.to_string_lossy().into_owned();
        match self.clipboard_owner.copy_text(&text) {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Caminho copiado: {text}"));
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao copiar caminho: {error}"));
            }
        }
        cx.notify();
    }

    fn on_copy_image(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(image) = self.image.as_ref() else {
            self.error = Some("Nenhuma imagem para copiar".to_string());
            cx.notify();
            return;
        };
        match self
            .clipboard_owner
            .copy_image(&image.rgba, image.width, image.height)
        {
            Ok(()) => {
                self.error = None;
                self.status = Some("Imagem copiada para a área de transferência".to_string());
                let _ = crate::notifications::notify(
                    "Captura copiada",
                    "Imagem copiada para a área de transferência",
                );
                if self.settings.gui.quit_after_save_copy_export {
                    self.quit_app(cx);
                    return;
                }
            }
            Err(error) => {
                self.status = None;
                self.error = Some(format!("Falha ao copiar imagem: {error}"));
            }
        }
        cx.notify();
    }

    fn recording_mode_name(mode: RecordingMode) -> &'static str {
        match mode {
            RecordingMode::Screen => "screen",
            RecordingMode::Window => "window",
            RecordingMode::Region => "region",
        }
    }

    fn request_quit(&mut self, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            self.quit_after_recording = true;
            self.status = Some("Finalizando gravação antes de sair…".to_string());
            self.stop_recording(cx);
        } else if self.recording_finalizing {
            self.quit_after_recording = true;
        } else {
            self.quit_app(cx);
        }
        cx.notify();
    }

    /// Encerra o app garantindo handover da seleção ao helper antes do drop do
    /// backend (X11: handover ao clipboard manager; Wayland: helper servindo).
    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.clipboard_owner.prepare_quit() {
            let message = format!("Falha ao manter a área de transferência: {error}");
            eprintln!("specrust-gpui: {message}");
            self.error = Some(message);
            cx.notify();
        }
        cx.quit();
    }

    fn on_stop_recording_header(
        &mut self,
        _: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_recording(cx);
    }

    fn on_quit(&mut self, _: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.request_quit(cx);
    }

    fn app_icon_button(
        id: String,
        icon: region::OverlayIcon,
        tooltip: &'static str,
        size: f32,
        checked: bool,
        enabled: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement + 'static {
        let icon_color = if enabled {
            region::breeze_text()
        } else {
            region::breeze_disabled_text()
        };
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(size))
            .h(px(size))
            .rounded_md()
            .bg(if checked {
                rgb(region::BREEZE_HIGHLIGHT)
            } else {
                rgba(0x00000000)
            })
            .when(enabled, |style| style.cursor_pointer())
            .hover(move |style| {
                if checked {
                    style.bg(rgb(0x2d9bd4))
                } else {
                    style.bg(region::breeze_hover_bg())
                }
            })
            .tooltip(move |_, cx| {
                cx.new(|_| region::OverlayTooltip {
                    text: tooltip.to_string(),
                })
                .into()
            })
            .tooltip_show_delay(region::TOOLTIP_DELAY)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if enabled {
                    on_click(this, event, window, cx);
                }
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        region::paint_icon(window, bounds, icon, icon_color)
                    },
                )
                .size_full(),
            )
    }

    fn app_color_swatch(
        index: usize,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + 'static {
        div()
            .id(format!("editor-color-{index}"))
            .flex()
            .items_center()
            .justify_center()
            .w(px(20.0))
            .h(px(20.0))
            .rounded_full()
            .border_1()
            .border_color(if selected {
                rgb(0xfcfcfc)
            } else {
                rgba(0x00000000)
            })
            .cursor_pointer()
            .hover(|style| style.bg(region::breeze_hover_bg()))
            .tooltip(move |_, cx| {
                cx.new(|_| region::OverlayTooltip {
                    text: format!("Cor: {}", region::TOOL_COLOR_NAMES[index]),
                })
                .into()
            })
            .tooltip_show_delay(region::TOOLTIP_DELAY)
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.editor_select_color(index, cx);
            }))
            .child(
                div()
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded_full()
                    .bg(rgb(region::TOOL_COLORS[index]))
                    .border_1()
                    .border_color(rgba(0xfcfcfc4d)),
            )
    }

    fn viewer_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + 'static {
        let mut buttons: Vec<gpui::AnyElement> = Vec::new();
        buttons.push(
            Self::app_icon_button(
                "editor-undo".to_string(),
                region::OverlayIcon::Undo,
                "Desfazer",
                28.0,
                false,
                !self.history.is_empty(),
                cx,
                Self::on_editor_undo,
            )
            .into_any_element(),
        );
        buttons.push(
            Self::app_icon_button(
                "editor-redo".to_string(),
                region::OverlayIcon::Redo,
                "Refazer",
                28.0,
                false,
                !self.history_redo.is_empty(),
                cx,
                Self::on_editor_redo,
            )
            .into_any_element(),
        );
        buttons.push(
            div()
                .w(px(20.0))
                .h(px(1.0))
                .my_0p5()
                .bg(region::breeze_toolbar_border())
                .into_any_element(),
        );
        for tool in EditorTool::VIEWER_ORDER {
            let checked = self.editor_tool == tool;
            buttons.push(
                Self::app_icon_button(
                    tool.id().to_string(),
                    tool.icon(),
                    tool.label(),
                    28.0,
                    checked,
                    true,
                    cx,
                    move |this, event: &ClickEvent, window, cx| {
                        this.on_editor_tool_click(tool, event, window, cx);
                    },
                )
                .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_0p5()
            .px_1()
            .py_2()
            .bg(rgb(0x292c30))
            .border_r_1()
            .border_color(region::breeze_toolbar_border())
            .children(buttons)
    }

    fn viewer_options_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + 'static {
        let kind = self.editor_tool_options();
        let stroke_width = self.editor_stroke_width;
        let strength = self.editor_strength;
        let marker = self
            .next_marker
            .clamp(region::MARKER_MIN, region::MARKER_MAX);
        let (label, value, is_stroke, can_dec, can_inc) = match kind {
            region::ToolOptions::Stroke => (
                "Traço:",
                format!("{stroke_width} px"),
                true,
                stroke_width > region::STROKE_WIDTH_MIN,
                stroke_width < region::STROKE_WIDTH_MAX,
            ),
            region::ToolOptions::Text => (
                "Tamanho:",
                format!("{:.0} px", region::tool_text_size(stroke_width as f64)),
                true,
                stroke_width > region::STROKE_WIDTH_MIN,
                stroke_width < region::STROKE_WIDTH_MAX,
            ),
            region::ToolOptions::Effect => (
                "Força:",
                strength.to_string(),
                false,
                strength > region::STRENGTH_MIN,
                strength < region::STRENGTH_MAX,
            ),
            region::ToolOptions::Number => (
                "Número:",
                marker.to_string(),
                false,
                marker > region::MARKER_MIN,
                marker < region::MARKER_MAX,
            ),
            region::ToolOptions::None => ("", String::new(), false, false, false),
        };
        let mut row = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_4()
            .py_1()
            .bg(rgb(0x292c30))
            .border_t_1()
            .border_color(region::breeze_toolbar_border())
            .child(
                div()
                    .text_sm()
                    .text_color(region::breeze_muted_text())
                    .child(label),
            )
            .child(Self::app_icon_button(
                "viewer-option-minus".to_string(),
                region::OverlayIcon::Minus,
                "Diminuir",
                22.0,
                false,
                can_dec,
                cx,
                move |this, _, _, cx| {
                    if can_dec {
                        match kind {
                            region::ToolOptions::Stroke | region::ToolOptions::Text => {
                                this.editor_adjust_stroke(-1, cx)
                            }
                            region::ToolOptions::Effect => this.editor_adjust_strength(-1, cx),
                            region::ToolOptions::Number => this.editor_adjust_marker(-1, cx),
                            region::ToolOptions::None => {}
                        }
                    }
                },
            ))
            .child(
                div()
                    .w(px(48.0))
                    .flex()
                    .justify_center()
                    .text_sm()
                    .text_color(region::breeze_text())
                    .child(value),
            )
            .child(Self::app_icon_button(
                "viewer-option-plus".to_string(),
                region::OverlayIcon::Plus,
                "Aumentar",
                22.0,
                false,
                can_inc,
                cx,
                move |this, _, _, cx| {
                    if can_inc {
                        match kind {
                            region::ToolOptions::Stroke | region::ToolOptions::Text => {
                                this.editor_adjust_stroke(1, cx)
                            }
                            region::ToolOptions::Effect => this.editor_adjust_strength(1, cx),
                            region::ToolOptions::Number => this.editor_adjust_marker(1, cx),
                            region::ToolOptions::None => {}
                        }
                    }
                },
            ));
        if is_stroke {
            let mut swatches = Vec::with_capacity(region::TOOL_COLORS.len());
            for index in 0..region::TOOL_COLORS.len() {
                swatches.push(
                    Self::app_color_swatch(index, self.editor_color_index == index, cx)
                        .into_any_element(),
                );
            }
            row = row
                .child(
                    div()
                        .w(px(1.0))
                        .h(px(16.0))
                        .bg(region::breeze_toolbar_border()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .children(swatches),
                );
        }
        row
    }

    fn launch_card(
        id: &'static str,
        icon: region::OverlayIcon,
        title: String,
        subtitle: String,
        accent: bool,
        danger: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement + 'static {
        let record_icon = icon == region::OverlayIcon::Record;
        let icon_color = if danger || record_icon {
            rgb(region::BREEZE_RECORD)
        } else if accent {
            rgb(region::BREEZE_HIGHLIGHT)
        } else {
            region::breeze_text()
        };
        let icon_bg = if danger || record_icon {
            rgba(0xda445333)
        } else if accent {
            rgba(0x3daee926)
        } else {
            rgba(0xfcfcfc14)
        };
        div()
            .id(id)
            .w(px(236.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .p_3()
            .rounded_lg()
            .bg(if danger {
                rgba(0xda445326)
            } else {
                rgb(0x292c30)
            })
            .border_1()
            .border_color(if danger {
                rgba(0xda445399)
            } else if accent {
                rgba(0x3daee999)
            } else {
                region::breeze_toolbar_border()
            })
            .cursor_pointer()
            .hover(move |style| {
                style.bg(if danger {
                    rgba(0xda44533d)
                } else {
                    rgb(0x32363b)
                })
            })
            .on_click(cx.listener(on_click))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(38.0))
                    .h(px(38.0))
                    .rounded_full()
                    .bg(icon_bg)
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                region::paint_icon(window, bounds, icon, icon_color)
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if danger {
                                rgb(0xf2b8bd)
                            } else {
                                region::breeze_text()
                            })
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(region::breeze_muted_text())
                            .child(subtitle),
                    ),
            )
    }

    fn launch_text_button(
        id: &'static str,
        icon: region::OverlayIcon,
        label: &'static str,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement + 'static {
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_3()
            .py_1p5()
            .rounded_md()
            .bg(rgba(0x00000000))
            .cursor_pointer()
            .hover(|style| style.bg(region::breeze_hover_bg()))
            .on_click(cx.listener(on_click))
            .child(
                div().w(px(18.0)).h(px(18.0)).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            region::paint_icon(window, bounds, icon, region::breeze_text())
                        },
                    )
                    .size_full(),
                ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(region::breeze_text())
                    .child(label),
            )
    }

    fn on_setup_install(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.setup_installing {
            return;
        }
        self.setup_installing = true;
        self.error = None;
        self.status = Some("Instalando integração e atalhos…".to_string());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { integration::install() })
                .await;
            let _ = this.update(cx, |app, cx| app.finish_setup_install(result, cx));
        })
        .detach();
    }

    fn finish_setup_install(
        &mut self,
        result: Result<integration::IntegrationReport, String>,
        cx: &mut Context<Self>,
    ) {
        self.setup_installing = false;
        match result {
            Ok(mut report) => {
                if report.complete
                    && let Err(error) = integration::mark_onboarding_done()
                {
                    eprintln!("SPECRUST_SETUP_MARKER error={error}");
                    report.complete = false;
                    report
                        .warnings
                        .push(format!("Não foi possível gravar marcador: {error}"));
                }
                // Arquivos foram gravados: atualiza caches mesmo se houver
                // pendência no registro de atalhos.
                if let Ok(data_home) = integration::user_data_home() {
                    integration::spawn_cache_refresh(&data_home);
                }
                let mut message =
                    format!("Integração instalada: {} arquivo(s)", report.files.len());
                if report.shortcuts_registered > 0 {
                    message.push_str(&format!(
                        ", {} atalho(s) registrados",
                        report.shortcuts_registered
                    ));
                }
                if !report.warnings.is_empty() {
                    message.push_str(" • ");
                    message.push_str(&report.warnings.join(" • "));
                }
                eprintln!(
                    "SPECRUST_SETUP_INSTALLED files={} shortcuts={} warnings={} complete={}",
                    report.files.len(),
                    report.shortcuts_registered,
                    report.warnings.len(),
                    report.complete
                );
                self.error = None;
                self.status = Some(message);
                self.setup_report = Some(report);
            }
            Err(error) => {
                eprintln!("SPECRUST_SETUP_ERROR error={error}");
                self.status = None;
                self.error = Some(format!("Falha ao instalar integração: {error}"));
                self.setup_report = None;
            }
        }
        cx.notify();
    }

    fn leave_setup(&mut self, cx: &mut Context<Self>, status: String) {
        self.setup_dismissed = true;
        self.setup_report = None;
        self.error = None;
        self.page = Page::Launch;
        let pending = resume_after_setup(self.pending_startup.take());
        if !matches!(pending, Startup::Dialog) {
            self.start(pending, cx);
        }
        self.status = Some(status);
        cx.notify();
    }

    fn on_setup_skip(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        // "Agora não" não marca onboarding concluído: só adia na sessão atual.
        self.leave_setup(
            cx,
            "Você pode instalar a integração depois em Configurações → Integração e atalhos"
                .to_string(),
        );
    }

    fn on_setup_continue(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.leave_setup(cx, "SpecRust pronto".to_string());
    }

    fn on_open_setup(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Setup;
        self.setup_report = None;
        self.error = None;
        self.status = Some("Instalação da integração e atalhos globais".to_string());
        cx.notify();
    }

    fn setup_shortcut_row(
        label: &'static str,
        keys: &'static [&'static str],
    ) -> impl IntoElement + 'static {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(region::breeze_muted_text())
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .children(keys.iter().map(|key| {
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .bg(rgba(0xfcfcfc14))
                            .border_1()
                            .border_color(region::breeze_toolbar_border())
                            .text_xs()
                            .text_color(region::breeze_text())
                            .child((*key).to_string())
                    })),
            )
    }

    fn setup_check_row(label: &'static str) -> impl IntoElement + 'static {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x3daee926))
                    .child(
                        div().w(px(12.0)).h(px(12.0)).child(
                            canvas(
                                |_, _, _| {},
                                |bounds, _, window, _| {
                                    region::paint_icon(
                                        window,
                                        bounds,
                                        region::OverlayIcon::Accept,
                                        rgb(region::BREEZE_HIGHLIGHT),
                                    )
                                },
                            )
                            .size_full(),
                        ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(region::breeze_text())
                    .child(label),
            )
    }

    fn setup_page(&self, layout: SetupLayout, cx: &mut Context<Self>) -> impl IntoElement {
        let outer = px(layout.outer_padding);
        let gap = if layout.compact { 8.0 } else { 16.0 };
        let card_padding = if layout.compact { 12.0 } else { 16.0 };
        let scroll = |content: gpui::Div| {
            div()
                .id("setup-scroll")
                .size_full()
                .flex()
                .flex_col()
                .justify_start()
                .p(outer)
                .child(
                    div()
                        .id("setup-content")
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_y_scroll()
                        .pb(outer)
                        .child(content),
                )
        };

        if let Some(report) = &self.setup_report {
            let mut card = div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .p(px(card_padding))
                .rounded_lg()
                .bg(rgb(0x292c30))
                .border_1()
                .border_color(rgba(0x27ae6099))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div().w(px(20.0)).h(px(20.0)).child(
                                canvas(
                                    |_, _, _| {},
                                    |bounds, _, window, _| {
                                        region::paint_icon(
                                            window,
                                            bounds,
                                            region::OverlayIcon::Accept,
                                            rgb(0x6cc070),
                                        )
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .child(
                            div()
                                .text_lg()
                                .when(layout.compact, |el| el.text_base())
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0x6cc070))
                                .child(if report.complete {
                                    "Integração instalada com sucesso"
                                } else {
                                    "Integração instalada com pendências"
                                }),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .when(layout.compact, |el| el.text_xs())
                        .text_color(region::breeze_text())
                        .child(format!(
                            "{} arquivo(s) gravados • {} atalho(s) globais registrados",
                            report.files.len(),
                            report.shortcuts_registered
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(region::breeze_muted_text())
                        .child(format!("Comando configurado: {}", report.command.display())),
                );
            for file in &report.files {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(region::breeze_muted_text())
                        .child(file.display().to_string()),
                );
            }
            for warning in &report.warnings {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xf2b8bd))
                        .child(warning.clone()),
                );
            }
            let content = div()
                .w(px(layout.content_max_width))
                .max_w_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xl()
                                .when(layout.compact, |el| el.text_lg())
                                .font_weight(FontWeight::BOLD)
                                .text_color(region::breeze_text())
                                .child("Instalação e atalhos globais"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .when(layout.compact, |el| el.text_xs())
                                .text_color(region::breeze_muted_text())
                                .child("Atalhos ativos; o SpecRust inicia em segundo plano para responder a eles."),
                        ),
                )
                .child(card);
            return scroll(content).child(
                div()
                    .flex_shrink_0()
                    .pt(outer)
                    .flex()
                    .flex_row()
                    .justify_end()
                    .child(
                        div()
                            .id("setup-continue")
                            .px_4()
                            .py_1p5()
                            .rounded_md()
                            .bg(rgb(0x1f7ea8))
                            .text_sm()
                            .text_color(rgb(0xfcfcfc))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x1a6b8f)))
                            .on_click(cx.listener(Self::on_setup_continue))
                            .child("Continuar"),
                    ),
            );
        }

        let card_style = || {
            div()
                .when(layout.compact, |el| el.w_full())
                .when(!layout.compact, |el| el.w(px(layout.card_width)))
                .max_w_full()
                .flex()
                .flex_col()
                .gap_2()
                .p(px(card_padding))
                .rounded_lg()
                .bg(rgb(0x292c30))
                .border_1()
                .border_color(region::breeze_toolbar_border())
        };
        let card_installed = card_style()
            .child(
                div()
                    .text_sm()
                    .when(layout.compact, |el| el.text_xs())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(region::breeze_text())
                    .child("O que será instalado"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(region::breeze_muted_text())
                    .child("Tudo fica em ~/.local e ~/.config; nada no sistema."),
            )
            .child(Self::setup_check_row(
                "Aplicativo no menu e ícone do usuário",
            ))
            .child(Self::setup_check_row("Serviço D-Bus do usuário"))
            .child(Self::setup_check_row(
                "Início automático em segundo plano (--dbus)",
            ))
            .child(Self::setup_check_row(
                "Atalhos globais registrados no KGlobalAccel",
            ))
            .child(
                div()
                    .mt_1()
                    .text_xs()
                    .text_color(region::breeze_muted_text())
                    .child("~/.config/autostart/org.specrust.SpecRust.desktop"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(region::breeze_muted_text())
                    .child("~/.local/share/applications/org.specrust.SpecRust.desktop"),
            );
        let card_shortcuts = card_style()
            .child(
                div()
                    .text_sm()
                    .when(layout.compact, |el| el.text_xs())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(region::breeze_text())
                    .child("Atalhos padrão"),
            )
            .child(Self::setup_shortcut_row(
                "Capturar região",
                &["Meta+Shift+Print"],
            ))
            .child(Self::setup_shortcut_row(
                "Capturar tela inteira",
                &["Shift+Print"],
            ))
            .child(Self::setup_shortcut_row(
                "Capturar janela ativa",
                &["Meta+Print"],
            ))
            .child(Self::setup_shortcut_row(
                "Capturar janela sob o cursor",
                &["Meta+Ctrl+Print"],
            ))
            .child(Self::setup_shortcut_row(
                "Iniciar/parar gravação da tela",
                &["Meta+Alt+R"],
            ))
            .child(Self::setup_shortcut_row(
                "Iniciar/parar gravação da região",
                &["Meta+Shift+R", "Meta+R"],
            ))
            .child(Self::setup_shortcut_row(
                "Iniciar/parar gravação de janela",
                &["Meta+Ctrl+R"],
            ))
            .child(Self::setup_shortcut_row(
                "Abrir SpecRust",
                &["Print", "Meta+Shift+S"],
            ))
            .child(
                div()
                    .mt_1()
                    .text_xs()
                    .text_color(region::breeze_muted_text())
                    .child(
                        "Depois você pode alterar em Configurações → Atalhos ou no Sistema KDE.",
                    ),
            );

        let mut content = div()
            .w(px(layout.content_max_width))
            .max_w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .child(
                                        canvas(|_, _, _| {}, |bounds, _, window, _| {
                                            region::paint_icon(
                                                window,
                                                bounds,
                                                region::OverlayIcon::Settings,
                                                rgb(region::BREEZE_HIGHLIGHT),
                                            )
                                        })
                                        .size_full(),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xl()
                                    .when(layout.compact, |el| el.text_lg())
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(region::breeze_text())
                                    .child("Instalação e atalhos globais"),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .when(layout.compact, |el| el.text_xs())
                            .text_color(region::breeze_muted_text())
                            .child(
                                "Sem root: instala a integração no seu usuário e registra os atalhos de captura e gravação no KDE.",
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_start()
                    .gap(px(gap))
                    .child(card_installed)
                    .child(card_shortcuts),
            );
        if let Some(error) = &self.error {
            content = content.child(
                div()
                    .w_full()
                    .p(px(card_padding))
                    .rounded_md()
                    .bg(rgba(0xda445326))
                    .border_1()
                    .border_color(rgba(0xda445399))
                    .text_xs()
                    .text_color(rgb(0xf2b8bd))
                    .child(error.clone()),
            );
        }
        // Botões ficam fora da área de rolagem: sempre visíveis e alcançáveis.
        scroll(content).child(
            div()
                .flex_shrink_0()
                .pt(outer)
                .flex()
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    div()
                        .id("setup-skip")
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(rgba(0x00000000))
                        .text_sm()
                        .text_color(region::breeze_muted_text())
                        .when(!self.setup_installing, |el| {
                            el.cursor_pointer()
                                .hover(|style| style.bg(region::breeze_hover_bg()))
                                .on_click(cx.listener(Self::on_setup_skip))
                        })
                        .child("Agora não"),
                )
                .child(
                    div()
                        .id("setup-install")
                        .px_4()
                        .py_1p5()
                        .rounded_md()
                        .bg(if self.setup_installing {
                            rgba(0x1f7ea855)
                        } else {
                            rgb(0x1f7ea8)
                        })
                        .text_sm()
                        .text_color(rgb(0xfcfcfc))
                        .when(!self.setup_installing, |el| {
                            el.cursor_pointer()
                                .hover(|style| style.bg(rgb(0x1a6b8f)))
                                .on_click(cx.listener(Self::on_setup_install))
                        })
                        .child(if self.setup_installing {
                            "Instalando…"
                        } else {
                            "Instalar integração e atalhos"
                        }),
                ),
        )
    }

    fn launch_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let backend = self
            .platform
            .kwin_backend
            .map(|backend| format!("KWin {backend}"))
            .unwrap_or_else(|| self.platform.platform.class_name().to_string());
        let platform_label = if self.platform.is_wayland {
            "Wayland"
        } else if self.platform.is_x11 {
            "X11"
        } else {
            "Captura"
        };
        let mode = self.settings.gui.capture_mode;
        let mode_label = capture_mode_label(mode);
        let recording = self.recording.is_some();
        let record_title = if recording {
            "Parar gravação".to_string()
        } else if self.recording_finalizing {
            "Finalizando…".to_string()
        } else {
            "Gravar tela".to_string()
        };
        let record_subtitle = if recording {
            "Finalizar e salvar o vídeo".to_string()
        } else {
            "Tela + áudio do sistema".to_string()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_5()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(region::breeze_text())
                            .child("SpecRust"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(region::breeze_muted_text())
                            .child("Captura de tela e gravação para KDE Plasma"),
                    )
                    .child(
                        div()
                            .mt_1()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(region::breeze_muted_text())
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(rgb(region::BREEZE_HIGHLIGHT)),
                            )
                            .child(format!("{backend} • {platform_label} • modo: {mode_label}")),
                    ),
            )
            .child(
                div()
                    .w(px(760.0))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(region::breeze_muted_text())
                            .child("CAPTURAR"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_3()
                            .justify_center()
                            .child(Self::launch_card(
                                "launch-region",
                                region::OverlayIcon::Crop,
                                "Região retangular".to_string(),
                                "Selecione e edite a área".to_string(),
                                true,
                                false,
                                cx,
                                Self::on_capture_region,
                            ))
                            .child(Self::launch_card(
                                "launch-fullscreen",
                                region::OverlayIcon::Monitor,
                                "Tela inteira".to_string(),
                                "Capturar todo o workspace".to_string(),
                                false,
                                false,
                                cx,
                                Self::on_capture_fullscreen,
                            ))
                            .child(Self::launch_card(
                                "launch-capture",
                                region::OverlayIcon::Camera,
                                "Capturar".to_string(),
                                format!("Modo atual: {mode_label}"),
                                false,
                                false,
                                cx,
                                Self::on_capture,
                            )),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(region::breeze_muted_text())
                            .child("GRAVAR"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_3()
                            .justify_center()
                            .child(Self::launch_card(
                                "launch-record",
                                region::OverlayIcon::Record,
                                record_title,
                                record_subtitle,
                                false,
                                recording,
                                cx,
                                Self::on_toggle_recording,
                            ))
                            .child(Self::launch_card(
                                "launch-record-region",
                                region::OverlayIcon::Crop,
                                "Gravar região".to_string(),
                                "Só a área selecionada".to_string(),
                                false,
                                false,
                                cx,
                                Self::on_record_region,
                            ))
                            .child(Self::launch_card(
                                "launch-record-window",
                                region::OverlayIcon::Window,
                                "Gravar janela".to_string(),
                                "Janela do KWin".to_string(),
                                false,
                                false,
                                cx,
                                Self::on_record_window,
                            )),
                    ),
            )
            .child(
                div()
                    .mt_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(Self::launch_text_button(
                        "launch-settings",
                        region::OverlayIcon::Settings,
                        "Configurações",
                        cx,
                        Self::on_open_settings,
                    ))
                    .child(Self::launch_text_button(
                        "launch-quit",
                        region::OverlayIcon::Cancel,
                        "Sair",
                        cx,
                        Self::on_quit,
                    )),
            )
    }

    fn viewer_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let image = self.image.as_ref();
        let info_title = image
            .map(|image| image.title.clone())
            .unwrap_or_else(|| "Visualizador".to_string());
        let info_dims = image
            .map(|image| format!("{} × {} px", image.width, image.height))
            .unwrap_or_default();
        let image_width = image.map(|image| image.width).unwrap_or(0);
        let image_height = image.map(|image| image.height).unwrap_or(0);
        let image_element = match image {
            Some(image) => img(ImageSource::Render(image.render.clone()))
                .size_full()
                .object_fit(ObjectFit::Contain),
            None => img(ImageSource::Render(Arc::new(RenderImage::new(
                smallvec::SmallVec::new(),
            ))))
            .size_full()
            .object_fit(ObjectFit::Contain),
        };
        let drag_start = self.drag_start;
        let drag_current = self.drag_current;
        let preview_freehand = self.editor_tool == EditorTool::Freehand;
        let drag_points = if preview_freehand {
            self.drag_points.clone()
        } else {
            Vec::new()
        };
        let bounds_slot = self.stage_bounds.clone();
        let stage = div()
            .id("image-stage")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x1b1e20))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_stage_mouse_down))
            .on_mouse_move(cx.listener(Self::on_stage_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_stage_mouse_up))
            .child(image_element)
            .child(
                canvas(
                    move |bounds, _, _| {
                        bounds_slot.set(Some(bounds));
                    },
                    move |bounds, _, window, _| {
                        if preview_freehand {
                            if drag_points.len() >= 2 {
                                let mut builder = PathBuilder::stroke(px(4.0));
                                for (index, image_point) in drag_points.iter().enumerate() {
                                    let window_point = image_to_window(
                                        *image_point,
                                        bounds,
                                        image_width,
                                        image_height,
                                    );
                                    if index == 0 {
                                        builder.move_to(window_point);
                                    } else {
                                        builder.line_to(window_point);
                                    }
                                }
                                if let Ok(path) = builder.build() {
                                    window.paint_path(path, rgb(region::BREEZE_HIGHLIGHT));
                                }
                            }
                        } else if let (Some(start), Some(current)) = (drag_start, drag_current) {
                            let a = image_to_window(start, bounds, image_width, image_height);
                            let b = image_to_window(current, bounds, image_width, image_height);
                            let left = a.x.min(b.x);
                            let top = a.y.min(b.y);
                            let width = (a.x - b.x).abs();
                            let height = (a.y - b.y).abs();
                            if width > px(0.0) && height > px(0.0) {
                                window.paint_quad(quad(
                                    Bounds::new(point(left, top), size(width, height)),
                                    px(0.0),
                                    rgba(0x3daee940),
                                    px(2.0),
                                    rgb(region::BREEZE_HIGHLIGHT),
                                    gpui::BorderStyle::Solid,
                                ));
                            }
                        }
                    },
                )
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size_full(),
            );
        let toolbar = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_3()
            .py_2()
            .bg(rgb(0x292c30))
            .border_b_1()
            .border_color(region::breeze_toolbar_border())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(region::breeze_text())
                            .child(info_title),
                    )
                    .when(!info_dims.is_empty(), |element| {
                        element.child(
                            div()
                                .text_xs()
                                .text_color(region::breeze_muted_text())
                                .child(info_dims),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_0p5()
                    .child(Self::app_icon_button(
                        "viewer-save".to_string(),
                        region::OverlayIcon::Save,
                        "Salvar",
                        32.0,
                        false,
                        true,
                        cx,
                        Self::on_save,
                    ))
                    .child(Self::app_icon_button(
                        "viewer-save-as".to_string(),
                        region::OverlayIcon::Folder,
                        "Salvar como…",
                        32.0,
                        false,
                        true,
                        cx,
                        Self::on_save_as,
                    ))
                    .child(Self::app_icon_button(
                        "viewer-copy-image".to_string(),
                        region::OverlayIcon::Copy,
                        "Copiar imagem",
                        32.0,
                        false,
                        true,
                        cx,
                        Self::on_copy_image,
                    ))
                    .child(Self::app_icon_button(
                        "viewer-copy-path".to_string(),
                        region::OverlayIcon::Share,
                        "Copiar caminho",
                        32.0,
                        false,
                        true,
                        cx,
                        Self::on_copy_path,
                    ))
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(18.0))
                            .mx_1()
                            .bg(region::breeze_toolbar_border()),
                    )
                    .child(Self::app_icon_button(
                        "viewer-ocr".to_string(),
                        region::OverlayIcon::Ocr,
                        if self.ocr_running {
                            "OCR em andamento…"
                        } else {
                            "Executar OCR"
                        },
                        32.0,
                        self.ocr_running,
                        !self.ocr_running,
                        cx,
                        Self::on_run_ocr,
                    ))
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(18.0))
                            .mx_1()
                            .bg(region::breeze_toolbar_border()),
                    )
                    .child(Self::app_icon_button(
                        "viewer-close".to_string(),
                        region::OverlayIcon::Cancel,
                        "Fechar imagem",
                        32.0,
                        false,
                        true,
                        cx,
                        Self::on_close_viewer,
                    )),
            );
        let sidebar = image.map(|_| self.viewer_sidebar(cx).into_any_element());
        let options_footer =
            if image.is_some() && self.editor_tool_options() != region::ToolOptions::None {
                Some(self.viewer_options_footer(cx).into_any_element())
            } else {
                None
            };
        let ocr_panel = if self.ocr_running || self.ocr_text.is_some() {
            Some(self.ocr_panel(cx).into_any_element())
        } else {
            None
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1b1e20))
            .child(toolbar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .children(sidebar)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(stage)
                            .children(options_footer)
                            .children(ocr_panel),
                    ),
            )
    }

    fn setting_toggle_row(
        &self,
        toggle: SettingToggle,
        value: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_6()
            .border_b_1()
            .border_color(rgb(0x343a40))
            .pb_2()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0xa1a9b1))
                    .child(toggle.label()),
            )
            .child(
                div()
                    .id(toggle.id())
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(if value { rgb(0x1f7a4c) } else { rgb(0x292c30) })
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |style| style.bg(if value { rgb(0x24905b) } else { rgb(0x363b40) }))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.on_toggle_setting(toggle, event, window, cx);
                    }))
                    .child(if value { "Ativado" } else { "Desativado" }),
            )
    }

    fn clickable_setting_row(
        &self,
        label: &'static str,
        id: &'static str,
        value: String,
        cx: &mut Context<Self>,
        handler: fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>),
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_6()
            .border_b_1()
            .border_color(rgb(0x343a40))
            .pb_2()
            .child(div().text_sm().text_color(rgb(0xa1a9b1)).child(label))
            .child(
                div()
                    .id(id)
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x292c30))
                    .text_sm()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0x363b40)))
                    .on_click(cx.listener(handler))
                    .child(format!("{value} ▸")),
            )
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = &self.settings;
        let mode = settings.gui.capture_mode;
        let format_value = settings.image_save.preferred_image_format.clone();
        let ocr_languages = settings.general.ocr_languages.clone();
        let mut chip_languages = self.ocr_available.clone();
        for code in &ocr_languages {
            if !chip_languages.iter().any(|available| available == code) {
                chip_languages.push(code.clone());
            }
        }
        let shortcut_rows: Vec<(usize, String, String, bool)> = self
            .shortcut_editor
            .entries()
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let keys = format_key_sequence_list(self.shortcut_editor.keys(entry.id));
                let modified = self.shortcut_editor.keys(entry.id)
                    != self.shortcut_editor.saved_keys(entry.id);
                let label = if self.platform.is_wayland {
                    entry.wayland_label.unwrap_or(entry.label)
                } else {
                    entry.label
                };
                (index, label.to_string(), keys, modified)
            })
            .collect();
        let shortcuts_modified = self.shortcut_editor.is_modified();
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_6()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(i18n::tr("Configure SpecRust…")),
                    )
                    .child(
                        div()
                            .id("settings-back")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x292c30))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x363b40)))
                            .on_click(cx.listener(Self::on_back))
                            .child(i18n::tr("Back")),
                    ),
            )
            .child(div().text_xs().text_color(rgb(0xa1a9b1)).child(format!(
                "Arquivo: {} • clique nos valores para alterar e salvar",
                app_config::config_path().display()
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x292c30))
                    .border_1()
                    .border_color(region::breeze_toolbar_border())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(region::breeze_text())
                                    .child("Integração e atalhos globais"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(region::breeze_muted_text())
                                    .child("Instala .desktop, autostart e atalhos KGlobalAccel no usuário"),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-integration")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x1f7ea8))
                            .text_sm()
                            .text_color(rgb(0xfcfcfc))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x1a6b8f)))
                            .on_click(cx.listener(Self::on_open_setup))
                            .child("Abrir instalação"),
                    ),
            )
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.clickable_setting_row(
                        "Modo de captura",
                        "setting-capture-mode",
                        capture_mode_label(mode).to_string(),
                        cx,
                        Self::on_cycle_capture_mode,
                    ))
                    .child(self.clickable_setting_row(
                        "Atraso de captura",
                        "setting-capture-delay",
                        format!("{:.1}s", settings.gui.capture_delay),
                        cx,
                        Self::on_cycle_capture_delay,
                    ))
                    .child(self.clickable_setting_row(
                        "Formato preferido",
                        "setting-image-format",
                        format_value,
                        cx,
                        Self::on_cycle_image_format,
                    ))
                    .child(self.clickable_setting_row(
                        "Formato de vídeo",
                        "setting-video-format",
                        video_format_label(settings.video_save.preferred_video_format).to_string(),
                        cx,
                        Self::on_cycle_video_format,
                    ))
                    .child(self.clickable_setting_row(
                        "Local de salvamento",
                        "setting-image-save-location",
                        settings.image_save.image_save_location.clone(),
                        cx,
                        Self::on_edit_image_save_location,
                    ))
                    .child(self.clickable_setting_row(
                        "Template de nome",
                        "setting-image-template",
                        settings.image_save.image_filename_template.clone(),
                        cx,
                        Self::on_edit_image_template,
                    ))
                    .child(self.clickable_setting_row(
                        "Qualidade de compressão",
                        "setting-compression-quality",
                        settings.image_save.image_compression_quality.to_string(),
                        cx,
                        Self::on_cycle_compression_quality,
                    ))
                    .child(self.clickable_setting_row(
                        "Local de gravação",
                        "setting-video-save-location",
                        settings.video_save.video_save_location.clone(),
                        cx,
                        Self::on_edit_video_save_location,
                    ))
                    .child(self.clickable_setting_row(
                        "Template de vídeo",
                        "setting-video-template",
                        settings.video_save.video_filename_template.clone(),
                        cx,
                        Self::on_edit_video_template,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::AutoSaveImage,
                        settings.general.auto_save_image,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::CloseAfterOcr,
                        settings.general.close_after_ocr,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::IncludePointer,
                        settings.gui.include_pointer,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::IncludeDecorations,
                        settings.gui.include_decorations,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::IncludeShadow,
                        settings.gui.include_shadow,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::ReleaseToCapture,
                        settings.general.use_release_to_capture,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::LightMaskColor,
                        settings.general.use_light_mask_color,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::QuitAfterSave,
                        settings.gui.quit_after_save_copy_export,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::VideoSystemAudio,
                        settings.gui.video_record_system_audio,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::VideoMicrophone,
                        settings.gui.video_record_microphone,
                        cx,
                    ))
                    .child(self.setting_toggle_row(
                        SettingToggle::VideoIncludePointer,
                        settings.gui.video_include_pointer,
                        cx,
                    ))
                    .child(
                        div()
                            .pt_1()
                            .text_sm()
                            .text_color(rgb(0xa1a9b1))
                            .child(format!(
                                "Idiomas OCR (máx. {}): {}",
                                specrust_ocr::MAX_OCR_LANGUAGES,
                                if ocr_languages.is_empty() {
                                    "automático".to_string()
                                } else {
                                    ocr_languages.join(", ")
                                }
                            )),
                    )
                    .when(self.ocr_available.is_empty(), |element| {
                        element.child(div().text_xs().text_color(rgb(0xf28b82)).child(
                            "Tesseract não detectado; instale tesseract-ocr e os dados de idioma.",
                        ))
                    })
                    .child(div().flex().flex_row().flex_wrap().gap_2().children(
                        chip_languages.into_iter().map(|code| {
                            let selected = ocr_languages.iter().any(|current| current == &code);
                            let click_code = code.clone();
                            div()
                                .id(format!("setting-ocr-{code}"))
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .bg(if selected {
                                    rgb(0x3daee9)
                                } else {
                                    rgb(0x292c30)
                                })
                                .text_sm()
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(0x363b40)))
                                .on_click(cx.listener(
                                    move |this, event: &ClickEvent, window, cx| {
                                        this.on_toggle_ocr_language(
                                            click_code.clone(),
                                            event,
                                            window,
                                            cx,
                                        );
                                    },
                                ))
                                .child(code)
                        }),
                    ))
                    .child(
                        div()
                            .pt_2()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child("Atalhos globais"),
                    )
                    .child(div().text_xs().text_color(rgb(0xa1a9b1)).child(
                        "Clique em um atalho para editar; use Aplicar para gravar no KGlobalAccel.",
                    ))
                    .children(
                        shortcut_rows
                            .into_iter()
                            .map(|(index, label, keys, modified)| {
                                div()
                                    .id(format!("setting-shortcut-{index}"))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .border_b_1()
                                    .border_color(rgb(0x343a40))
                                    .pb_1()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x292c30)))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.on_edit_shortcut(index, cx);
                                    }))
                                    .child(div().text_sm().text_color(rgb(0xa1a9b1)).child(label))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(if modified {
                                                rgb(0xf67400)
                                            } else {
                                                rgb(0xfcfcfc)
                                            })
                                            .child(if keys.is_empty() {
                                                "(sem atalho)".to_string()
                                            } else {
                                                keys
                                            }),
                                    )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .id("shortcuts-apply")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(if shortcuts_modified {
                                        rgb(0x1f7ea8)
                                    } else {
                                        rgb(0x292c30)
                                    })
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x1a6b8f)))
                                    .on_click(cx.listener(Self::on_apply_shortcuts))
                                    .child("Aplicar atalhos"),
                            )
                            .child(
                                div()
                                    .id("shortcuts-defaults")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(0x292c30))
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x363b40)))
                                    .on_click(cx.listener(Self::on_restore_default_shortcuts))
                                    .child("Restaurar padrões"),
                            ),
                    ),
            )
    }
}

impl Render for SpecRustApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_4()
            .py_2()
            .bg(rgb(0x292c30))
            .border_b_1()
            .border_color(rgb(0x3a3f45))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(region::breeze_text())
                            .child("SpecRust"),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_full()
                            .bg(rgba(0xfcfcfc14))
                            .text_xs()
                            .text_color(region::breeze_muted_text())
                            .child(specrust_cli::APP_VERSION),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .when(self.recording.is_some(), |row| {
                        row.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(0x3a2124))
                                .border_1()
                                .border_color(rgb(0x6b2a31))
                                .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(0xda4453)))
                                .child(div().text_xs().text_color(rgb(0xf2b8bd)).child("Gravando"))
                                .child(
                                    div()
                                        .id("header-stop-recording")
                                        .px_2()
                                        .py_0p5()
                                        .rounded_md()
                                        .bg(rgb(0xb33a46))
                                        .text_xs()
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .hover(|style| style.bg(rgb(0x9e2f3a)))
                                        .on_click(cx.listener(Self::on_stop_recording_header))
                                        .child("Parar gravação"),
                                ),
                        )
                    })
                    .when(self.recording_finalizing, |row| {
                        row.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(rgb(0xf2b8bd))
                                .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(0xda4453)))
                                .child("Finalizando…"),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(region::breeze_muted_text())
                            .child(format!(
                                "{} • {}",
                                self.platform
                                    .kwin_backend
                                    .map(|backend| format!("KWin {backend}"))
                                    .unwrap_or_else(|| self
                                        .platform
                                        .platform
                                        .class_name()
                                        .to_string()),
                                if self.platform.is_wayland {
                                    "Wayland"
                                } else if self.platform.is_x11 {
                                    "X11"
                                } else {
                                    "GPUI"
                                }
                            )),
                    ),
            );

        let viewport = window.viewport_size();
        let setup_layout = setup_layout_for(viewport.width.as_f32(), viewport.height.as_f32());
        let body = match self.page {
            Page::Launch => self.launch_page(cx).into_any_element(),
            Page::Viewer => self.viewer_page(cx).into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
            Page::Setup => self.setup_page(setup_layout, cx).into_any_element(),
        };

        let message = self
            .error
            .clone()
            .or_else(|| self.status.clone())
            .unwrap_or_default();
        let message_color = if self.error.is_some() {
            rgb(0xf28b82)
        } else {
            rgb(0x6cc070)
        };
        let footer = div()
            .w_full()
            .px_4()
            .py_2()
            .bg(rgb(0x292c30))
            .border_t_1()
            .border_color(region::breeze_toolbar_border())
            .text_xs()
            .text_color(message_color)
            .when(!message.is_empty(), |element| {
                element
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(message_color))
                    .child(message)
            });

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x202326))
            .text_color(region::breeze_text())
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
            .child(footer)
    }
}

pub fn run_gui(startup: Startup, probe_timeout_ms: Option<u64>, service: Option<ServiceHandle>) {
    application()
        .with_quit_mode(gpui::QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let (startup, pending_startup) =
                first_use_startup(startup, integration::onboarding_needed());
            let hidden_startup = matches!(startup, Startup::Daemon);
            let region_startup = match &startup {
                Startup::AutoCapture { grab_mode, .. } => *grab_mode == capture::GRAB_REGION,
                Startup::Record { mode, .. } => *mode == RecordingMode::Region,
                _ => false,
            };
            let entity = cx.new(|cx| {
                let mut app = SpecRustApp::new(service);
                app.spawn_ipc_poll(cx);
                app
            });
            // Mantém a entidade viva mesmo sem janela aberta (gravação em
            // andamento, bandeja/D-Bus e reabertura do visualizador). O handle
            // vive até o fim do processo, como o app no Qt.
            let _keepalive = Box::leak(Box::new(entity.clone()));
            entity.update(cx, |app, cx| {
                app.pending_startup = pending_startup;
                if !region_startup && !hidden_startup {
                    app.show_main_window(cx);
                }
                app.start(startup, cx);
            });
            cx.activate(true);
            if let Some(ms) = probe_timeout_ms {
                let probe_entity = entity.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(ms))
                        .await;
                    probe_entity.update(cx, |app, cx| app.quit_app(cx));
                })
                .detach();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_capture_modes_and_image_formats() {
        assert_eq!(
            next_capture_mode(CaptureMode::RectangularRegion),
            CaptureMode::AllScreens
        );
        assert_eq!(
            next_capture_mode(CaptureMode::FullScreen),
            CaptureMode::RectangularRegion
        );
        assert_eq!(next_image_format("png"), "jpeg");
        assert_eq!(next_image_format(".WebP"), "gif");
        assert_eq!(next_image_format("desconhecido"), "png");
        assert_eq!(next_image_format("ico"), "png");
        assert_eq!(
            next_video_format(VideoFormat::WebmVp9),
            VideoFormat::Mp4H264
        );
        assert_eq!(next_video_format(VideoFormat::Gif), VideoFormat::WebmVp9);
        assert_eq!(video_format_label(VideoFormat::WebP), "WebP animado");
        assert_eq!(next_capture_delay(0.0), 1.0);
        assert_eq!(next_capture_delay(10.0), 0.0);
        assert_eq!(next_capture_delay(5.0), 10.0);
        assert_eq!(next_compression_quality(90), 95);
        assert_eq!(next_compression_quality(100), 60);
        assert_eq!(next_compression_quality(77), 60);
    }

    #[test]
    fn maps_letterboxed_stage_coordinates_to_image_pixels() {
        let stage = Bounds::new(point(px(0.0), px(0.0)), size(px(800.0), px(600.0)));
        let (origin_x, origin_y, width, height) = displayed_image_rect(stage, 400, 400);
        assert_eq!(
            (origin_x, origin_y, width, height),
            (100.0, 0.0, 600.0, 600.0)
        );
        let mapped = window_to_image(point(px(400.0), px(300.0)), stage, 400, 400).unwrap();
        assert!((mapped.0 - 200.0).abs() < 1e-6 && (mapped.1 - 200.0).abs() < 1e-6);
        assert!(window_to_image(point(px(50.0), px(300.0)), stage, 400, 400).is_none());
        let window = image_to_window((200.0, 200.0), stage, 400, 400);
        assert!((window.x.as_f32() - 400.0).abs() < 1e-4);
        assert!((window.y.as_f32() - 300.0).abs() < 1e-4);
    }

    #[test]
    fn first_use_never_intercepts_explicit_capture_and_resumes_pending_startup() {
        let capture = Startup::AutoCapture {
            grab_mode: capture::GRAB_ALL_SCREENS,
            policy: AutoCapturePolicy {
                include_pointer: false,
                include_decorations: false,
                include_shadow: false,
                save: false,
                copy_image: false,
                copy_path: false,
                no_notify: false,
                explicit_output: None,
            },
        };
        let (effective, pending) = first_use_startup(capture.clone(), true);
        assert!(pending.is_none());
        assert!(matches!(effective, Startup::AutoCapture { .. }));

        let (effective, pending) = first_use_startup(Startup::Dialog, true);
        assert!(matches!(effective, Startup::Dialog));
        assert!(matches!(pending, Some(Startup::Dialog)));

        let (effective, pending) = first_use_startup(Startup::Dialog, false);
        assert!(matches!(effective, Startup::Dialog));
        assert!(pending.is_none());

        // Retomada preserva integralmente uma captura explícita pendente.
        let resumed = resume_after_setup(Some(capture));
        assert!(matches!(
            resumed,
            Startup::AutoCapture {
                grab_mode,
                ..
            } if grab_mode == capture::GRAB_ALL_SCREENS
        ));
        assert!(matches!(resume_after_setup(None), Startup::Dialog));
    }

    #[test]
    fn capture_policy_from_plan_does_not_create_unrequested_autosave() {
        use specrust_capture::orchestration::{GrabModeSet, ShutterModes};
        use specrust_cli::{parse_argv, resolve_with_paths};
        use specrust_config::{DefaultLocations, KConfigFile};

        let settings = Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        );
        let resolve_args = |args: &[&str]| {
            let strings: Vec<String> = args.iter().map(|value| (*value).to_string()).collect();
            let invocation = parse_argv(&strings).unwrap();
            let specrust_cli::ParsedAction::Run(cli) = invocation.action else {
                panic!("expected Run invocation");
            };
            let plan = resolve_with_paths(&cli, &settings, GrabModeSet::xcb(2), ShutterModes::BOTH);
            let actions = specrust_cli::export_actions(&plan, &settings);
            policy_from_capture_command(
                &settings,
                plan.include_pointer,
                plan.include_decorations,
                plan.include_shadow,
                plan.output.as_deref(),
                plan.no_notify,
                Some(actions),
            )
        };

        let copy_image = resolve_args(&["specrust", "--background", "-f", "-c"]);
        assert!(copy_image.copy_image);
        assert!(!copy_image.save);
        assert!(!copy_image.copy_path);

        let copy_path = resolve_args(&["specrust", "--background", "-f", "--copy-path", "-n"]);
        assert!(copy_path.save);
        assert!(copy_path.copy_path);
        assert!(!copy_path.copy_image);
        assert!(copy_path.no_notify);

        let save_only = resolve_args(&["specrust", "--background", "-f"]);
        assert!(save_only.save);
        assert!(!save_only.copy_image);
        assert!(!save_only.copy_path);
    }

    #[test]
    fn forwarded_background_activation_never_requests_primary_quit() {
        use specrust_app::AppActor;
        use specrust_capture::orchestration::{GrabModeSet, ShutterModes};
        use specrust_config::{DefaultLocations, KConfigFile};

        let settings = Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        );
        let mut actor = AppActor::new(GrabModeSet::xcb(2), ShutterModes::BOTH);
        let commands = actor
            .handle_activation_args(
                &[
                    "specrust".into(),
                    "--background".into(),
                    "-f".into(),
                    "-c".into(),
                ],
                "/tmp",
                &settings,
            )
            .unwrap();
        let AppCommand::Capture {
            start_mode,
            export_actions,
            ..
        } = &commands[0]
        else {
            panic!("expected Capture command");
        };
        assert_eq!(*start_mode, StartMode::Background);
        assert_eq!(*export_actions, Some(ExportAction::COPY_IMAGE));
        // A ativação encaminhada não produz estado de encerramento do primário.
        assert!(!primary_quit_after_capture(
            *start_mode,
            settings.gui.quit_after_save_copy_export
        ));
        // Apenas `quitAfterSaveCopyExport` do usuário pode encerrar o primário.
        assert!(primary_quit_after_capture(*start_mode, true));
    }

    #[test]
    fn save_target_overwrites_current_file_or_falls_back_to_autosave() {
        use specrust_config::{DefaultLocations, KConfigFile};

        let settings = Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        );
        assert_eq!(
            save_target_for(None, &settings).unwrap(),
            SaveTarget::Autosave
        );
        assert_eq!(
            save_target_for(Some(Path::new("/tmp/foto.png")), &settings).unwrap(),
            SaveTarget::Overwrite(PathBuf::from("/tmp/foto.png"))
        );
        assert_eq!(
            save_target_for(Some(Path::new("/tmp/foto.jpeg")), &settings).unwrap(),
            SaveTarget::Overwrite(PathBuf::from("/tmp/foto.jpeg"))
        );
        let error = save_target_for(Some(Path::new("/tmp/foto.exr")), &settings).unwrap_err();
        assert!(error.contains("/tmp/foto.exr"), "{error}");
    }

    #[test]
    fn recording_start_rollback_covers_pending_and_active_early_returns() {
        assert_eq!(
            recording_start_disposition(false, false, false),
            RecordingStartDisposition::Proceed
        );
        for (active, finalizing, pending) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert_eq!(
                recording_start_disposition(active, finalizing, pending),
                RecordingStartDisposition::Rollback
            );
        }
    }

    #[test]
    fn setup_layout_stacks_cards_on_small_viewports() {
        let small = setup_layout_for(640.0, 480.0);
        assert!(small.compact);
        assert_eq!(small.columns, 1);
        assert!(small.outer_padding < 24.0);
        let tiny_height = setup_layout_for(900.0, 420.0);
        assert_eq!(tiny_height.columns, 1);
        let normal = setup_layout_for(960.0, 640.0);
        assert!(!normal.compact);
        assert_eq!(normal.columns, 2);
    }

    #[test]
    fn main_window_options_carries_desktop_identity_and_server_decorations() {
        let bounds = Bounds::new(point(px(10.0), px(20.0)), size(px(960.0), px(640.0)));
        let options = main_window_options(bounds);
        assert_eq!(options.app_id.as_deref(), Some("org.specrust.SpecRust"));
        assert_eq!(
            options
                .titlebar
                .as_ref()
                .and_then(|titlebar| titlebar.title.as_ref())
                .map(|title| title.to_string()),
            Some("SpecRust".to_string())
        );
        assert_eq!(options.window_decorations, Some(WindowDecorations::Server));
        assert_eq!(options.window_bounds, Some(WindowBounds::Windowed(bounds)));
        let icon = options.icon.expect("ícone da janela principal");
        assert_eq!(icon.width(), identity::EXPECTED_ICON_SIZE);
        assert_eq!(icon.height(), identity::EXPECTED_ICON_SIZE);
        assert_eq!(
            icon.len(),
            (identity::EXPECTED_ICON_SIZE * identity::EXPECTED_ICON_SIZE * 4) as usize
        );
    }
}
