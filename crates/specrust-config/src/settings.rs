//! Typed settings mirrored from `spectacle.kcfg` (snapshot 6.8.80) with
//! KConfig-compatible defaults, parsing and serialization.

use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use specrust_domain::{CaptureMode, VideoFormat};

use crate::error::ConfigError;
use crate::kconfig::{
    KConfigFile, decode_list, decode_rect, decode_string, encode_float, encode_list, encode_rect,
    encode_string,
};
use crate::migrations::{MigrationContext, MigrationId, run_all as run_config_migrations};

const GENERAL: &str = "General";
const GUI: &str = "GuiConfig";
const IMAGE: &str = "ImageSave";
const VIDEO: &str = "VideoSave";

/// QRectF equivalent for the `selectionRect` setting (x, y, width, height).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn from_array(values: [f64; 4]) -> Self {
        Self::new(values[0], values[1], values[2], values[3])
    }

    fn to_array(self) -> [f64; 4] {
        [self.x, self.y, self.width, self.height]
    }
}

// ---------------------------------------------------------------------------
// Enums (canonical names follow KConfigXT choices in spectacle.kcfg)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LaunchAction {
    #[default]
    TakeRectangularScreenshot,
    TakeFullscreenScreenshot,
    UseLastUsedCaptureMode,
    DoNotTakeScreenshot,
}

impl LaunchAction {
    pub const fn as_kconfig(self) -> &'static str {
        match self {
            Self::TakeRectangularScreenshot => "TakeRectangularScreenshot",
            Self::TakeFullscreenScreenshot => "TakeFullscreenScreenshot",
            Self::UseLastUsedCaptureMode => "UseLastUsedCaptureMode",
            Self::DoNotTakeScreenshot => "DoNotTakeScreenshot",
        }
    }

    pub fn from_kconfig(raw: &str) -> Option<Self> {
        match raw.trim() {
            "TakeRectangularScreenshot" => Some(Self::TakeRectangularScreenshot),
            "TakeFullscreenScreenshot" => Some(Self::TakeFullscreenScreenshot),
            "UseLastUsedCaptureMode" | "UseLastUsedCapturemode" => {
                Some(Self::UseLastUsedCaptureMode)
            }
            "DoNotTakeScreenshot" => Some(Self::DoNotTakeScreenshot),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintKeyRunningAction {
    #[default]
    TakeNewScreenshot,
    StartNewInstance,
    FocusWindow,
}

impl PrintKeyRunningAction {
    pub const fn as_kconfig(self) -> &'static str {
        match self {
            Self::TakeNewScreenshot => "TakeNewScreenshot",
            Self::StartNewInstance => "StartNewInstance",
            Self::FocusWindow => "FocusWindow",
        }
    }

    pub fn from_kconfig(raw: &str) -> Option<Self> {
        match raw.trim() {
            "TakeNewScreenshot" => Some(Self::TakeNewScreenshot),
            "StartNewInstance" => Some(Self::StartNewInstance),
            "FocusWindow" => Some(Self::FocusWindow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardGroup {
    #[default]
    PostScreenshotDoNothing,
    PostScreenshotCopyImage,
    PostScreenshotCopyLocation,
}

impl ClipboardGroup {
    pub const fn as_kconfig(self) -> &'static str {
        match self {
            Self::PostScreenshotDoNothing => "PostScreenshotDoNothing",
            Self::PostScreenshotCopyImage => "PostScreenshotCopyImage",
            Self::PostScreenshotCopyLocation => "PostScreenshotCopyLocation",
        }
    }

    pub fn from_kconfig(raw: &str) -> Option<Self> {
        match raw.trim() {
            "PostScreenshotDoNothing" => Some(Self::PostScreenshotDoNothing),
            "PostScreenshotCopyImage" => Some(Self::PostScreenshotCopyImage),
            "PostScreenshotCopyLocation" => Some(Self::PostScreenshotCopyLocation),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShowMagnifier {
    ShowMagnifierNever,
    ShowMagnifierAlways,
    #[default]
    ShowMagnifierShiftHeld,
}

impl ShowMagnifier {
    pub const fn as_kconfig(self) -> &'static str {
        match self {
            Self::ShowMagnifierNever => "ShowMagnifierNever",
            Self::ShowMagnifierAlways => "ShowMagnifierAlways",
            Self::ShowMagnifierShiftHeld => "ShowMagnifierShiftHeld",
        }
    }

    pub fn from_kconfig(raw: &str) -> Option<Self> {
        match raw.trim() {
            "ShowMagnifierNever" => Some(Self::ShowMagnifierNever),
            "ShowMagnifierAlways" => Some(Self::ShowMagnifierAlways),
            "ShowMagnifierShiftHeld" => Some(Self::ShowMagnifierShiftHeld),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RememberSelectionRect {
    Never,
    Always,
    #[default]
    UntilClosed,
}

impl RememberSelectionRect {
    pub const fn as_kconfig(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::Always => "Always",
            Self::UntilClosed => "UntilClosed",
        }
    }

    pub fn from_kconfig(raw: &str) -> Option<Self> {
        match raw.trim() {
            "Never" => Some(Self::Never),
            "Always" => Some(Self::Always),
            "UntilClosed" | "UntilSpectacleIsClosed" => Some(Self::UntilClosed),
            _ => None,
        }
    }
}

fn capture_mode_as_kconfig(mode: CaptureMode) -> &'static str {
    match mode {
        CaptureMode::RectangularRegion => "RectangularRegion",
        CaptureMode::AllScreens => "AllScreens",
        CaptureMode::AllScreensScaled => "AllScreensScaled",
        CaptureMode::CurrentScreen => "CurrentScreen",
        CaptureMode::ActiveWindow => "ActiveWindow",
        CaptureMode::WindowUnderCursor => "WindowUnderCursor",
        CaptureMode::FullScreen => "FullScreen",
    }
}

fn capture_mode_from_kconfig(raw: &str) -> Option<CaptureMode> {
    match raw.trim() {
        "RectangularRegion" | "0" => Some(CaptureMode::RectangularRegion),
        "AllScreens" | "1" => Some(CaptureMode::AllScreens),
        "AllScreensScaled" | "2" => Some(CaptureMode::AllScreensScaled),
        "CurrentScreen" | "3" => Some(CaptureMode::CurrentScreen),
        "ActiveWindow" | "4" => Some(CaptureMode::ActiveWindow),
        "WindowUnderCursor" | "5" => Some(CaptureMode::WindowUnderCursor),
        "FullScreen" | "6" => Some(CaptureMode::FullScreen),
        _ => None,
    }
}

fn video_format_as_kconfig(format: VideoFormat) -> &'static str {
    match format {
        VideoFormat::WebmVp9 => "WebM_VP9",
        VideoFormat::Mp4H264 => "MP4_H264",
        VideoFormat::WebP => "WebP",
        VideoFormat::Gif => "Gif",
    }
}

fn video_format_from_kconfig(raw: &str) -> Option<VideoFormat> {
    match raw.trim() {
        "WebM_VP9" | "WebMVp9" | "DefaultFormat" | "1" => Some(VideoFormat::WebmVp9),
        "MP4_H264" | "Mp4H264" | "2" => Some(VideoFormat::Mp4H264),
        "WebP" | "4" => Some(VideoFormat::WebP),
        "Gif" | "8" => Some(VideoFormat::Gif),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Settings structs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct GeneralSettings {
    pub launch_action: LaunchAction,
    pub print_key_running_action: PrintKeyRunningAction,
    pub auto_save_image: bool,
    pub close_after_ocr: bool,
    pub clipboard_group: ClipboardGroup,
    pub use_light_mask_color: bool,
    pub show_magnifier: ShowMagnifier,
    pub use_release_to_capture: bool,
    pub remember_selection_rect: RememberSelectionRect,
    pub ocr_languages: Vec<String>,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            launch_action: LaunchAction::TakeRectangularScreenshot,
            print_key_running_action: PrintKeyRunningAction::TakeNewScreenshot,
            auto_save_image: false,
            close_after_ocr: false,
            clipboard_group: ClipboardGroup::PostScreenshotDoNothing,
            use_light_mask_color: false,
            show_magnifier: ShowMagnifier::ShowMagnifierShiftHeld,
            use_release_to_capture: false,
            remember_selection_rect: RememberSelectionRect::UntilClosed,
            ocr_languages: vec!["eng".to_string()],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuiConfigSettings {
    pub selection_rect: RectF,
    pub capture_on_click: bool,
    pub include_pointer: bool,
    pub video_include_pointer: bool,
    pub video_record_system_audio: bool,
    pub video_record_microphone: bool,
    pub include_decorations: bool,
    pub include_shadow: bool,
    pub quit_after_save_copy_export: bool,
    pub capture_delay: f64,
    pub capture_mode: CaptureMode,
}

impl Default for GuiConfigSettings {
    fn default() -> Self {
        Self {
            selection_rect: RectF::ZERO,
            capture_on_click: false,
            include_pointer: false,
            video_include_pointer: true,
            video_record_system_audio: false,
            video_record_microphone: false,
            include_decorations: true,
            include_shadow: true,
            quit_after_save_copy_export: false,
            capture_delay: 0.0,
            capture_mode: CaptureMode::AllScreens,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageSaveSettings {
    pub image_save_location: String,
    pub image_compression_quality: u32,
    pub preferred_image_format: String,
    pub image_filename_template: String,
    pub last_image_save_location: String,
    pub last_image_save_as_location: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VideoSaveSettings {
    pub video_save_location: String,
    pub preferred_video_format: VideoFormat,
    pub video_filename_template: String,
    pub last_video_save_location: String,
    pub last_video_save_as_location: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub general: GeneralSettings,
    pub gui: GuiConfigSettings,
    pub image_save: ImageSaveSettings,
    pub video_save: VideoSaveSettings,
}

/// Base directories used to resolve defaults for save locations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultLocations {
    pub pictures_dir: PathBuf,
    pub videos_dir: PathBuf,
}

impl DefaultLocations {
    pub fn new(pictures_dir: impl Into<PathBuf>, videos_dir: impl Into<PathBuf>) -> Self {
        Self {
            pictures_dir: pictures_dir.into(),
            videos_dir: videos_dir.into(),
        }
    }

    /// Resolve XDG Pictures/Videos directories from `user-dirs.dirs` (with
    /// `$HOME/Pictures` and `$HOME/Videos` fallbacks), matching QStandardPaths.
    pub fn from_env() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let config_home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        Self::from_user_dirs(&config_home, &home)
    }

    pub fn from_user_dirs(config_home: &Path, home: &Path) -> Self {
        let user_dirs_file = config_home.join("user-dirs.dirs");
        let content = fs::read_to_string(user_dirs_file).unwrap_or_default();
        let pictures = parse_xdg_user_dir(&content, home, "XDG_PICTURES_DIR")
            .unwrap_or_else(|| home.join("Pictures"));
        let videos = parse_xdg_user_dir(&content, home, "XDG_VIDEOS_DIR")
            .unwrap_or_else(|| home.join("Videos"));
        Self::new(pictures, videos)
    }
}

fn parse_xdg_user_dir(content: &str, home: &Path, key: &str) -> Option<PathBuf> {
    for line in content.lines() {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() != key {
            continue;
        }
        let value = value
            .trim()
            .trim_matches('"')
            .replace("\\$HOME", &home.to_string_lossy());
        let value = value.replace("$HOME", &home.to_string_lossy());
        if value.is_empty() {
            continue;
        }
        return Some(PathBuf::from(value));
    }
    None
}

/// Convert a local path to the KConfig `QUrl::fromLocalFile(...)` string form.
/// Absolute paths become `file:///absolute/path`. A trailing slash is preserved.
pub fn path_to_file_url(path: &Path) -> String {
    let mut text = path.to_string_lossy().into_owned();
    if !text.starts_with('/') {
        text.insert(0, '/');
    }
    format!("file://{text}")
}

/// Convert `file://...` URL back to a local path (spaces kept literal, as
/// KConfig/QUrl writes them for local files). Non-file URLs are returned as-is
/// through a PathBuf for diagnostics.
pub fn file_url_to_path(url: &str) -> PathBuf {
    if let Some(rest) = url.strip_prefix("file://") {
        // Strip optional host for file://localhost/path.
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        PathBuf::from(rest)
    } else {
        PathBuf::from(url)
    }
}

pub(crate) fn location_url_with_trailing_slash(path: &Path) -> String {
    let mut url = path_to_file_url(path);
    if !url.ends_with('/') {
        url.push('/');
    }
    url
}

impl Settings {
    /// Defaults from `spectacle.kcfg` and `ExportManager` code, using English
    /// template prefixes (`Screenshot`/`Screencast`); the shell may localize
    /// first-run templates via i18n.
    pub fn defaults(locations: &DefaultLocations) -> Self {
        let image_url =
            location_url_with_trailing_slash(&locations.pictures_dir.join("Screenshots"));
        let video_url = location_url_with_trailing_slash(&locations.videos_dir.join("Screencasts"));
        Self {
            general: GeneralSettings::default(),
            gui: GuiConfigSettings::default(),
            image_save: ImageSaveSettings {
                image_save_location: image_url.clone(),
                image_compression_quality: 90,
                preferred_image_format: "png".to_string(),
                image_filename_template: "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>".to_string(),
                last_image_save_location: image_url.clone(),
                last_image_save_as_location: image_url,
            },
            video_save: VideoSaveSettings {
                video_save_location: video_url.clone(),
                preferred_video_format: VideoFormat::WebmVp9,
                video_filename_template: "Screencast_<yyyy><MM><dd>_<HH><mm><ss>".to_string(),
                last_video_save_location: video_url.clone(),
                last_video_save_as_location: video_url,
            },
        }
    }

    /// Load typed settings from a parsed KConfig file. Missing or invalid keys
    /// fall back to defaults (mirroring KConfigXT). The file is not modified.
    pub fn from_kconfig(file: &KConfigFile, locations: &DefaultLocations) -> Self {
        let defaults = Self::defaults(locations);

        // KConfigXT default code appends the persisted translated folder name when
        // the save-location entry itself is absent.
        let default_image_url = if file.get_raw(IMAGE, "imageSaveLocation").is_none() {
            let folder = file
                .get_raw(IMAGE, "translatedScreenshotsFolder")
                .map(decode_string)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Screenshots".to_string());
            location_url_with_trailing_slash(&locations.pictures_dir.join(folder))
        } else {
            defaults.image_save.image_save_location.clone()
        };
        let default_video_url = if file.get_raw(VIDEO, "videoSaveLocation").is_none() {
            let folder = file
                .get_raw(VIDEO, "translatedScreencastsFolder")
                .map(decode_string)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Screencasts".to_string());
            location_url_with_trailing_slash(&locations.videos_dir.join(folder))
        } else {
            defaults.video_save.video_save_location.clone()
        };

        let general = GeneralSettings {
            launch_action: read_enum(
                file,
                GENERAL,
                "launchAction",
                defaults.general.launch_action,
                LaunchAction::from_kconfig,
            ),
            print_key_running_action: read_enum(
                file,
                GENERAL,
                "printKeyRunningAction",
                defaults.general.print_key_running_action,
                PrintKeyRunningAction::from_kconfig,
            ),
            auto_save_image: read_bool(
                file,
                GENERAL,
                "autoSaveImage",
                defaults.general.auto_save_image,
            ),
            close_after_ocr: read_bool(
                file,
                GENERAL,
                "closeAfterOcr",
                defaults.general.close_after_ocr,
            ),
            clipboard_group: read_enum(
                file,
                GENERAL,
                "clipboardGroup",
                defaults.general.clipboard_group,
                ClipboardGroup::from_kconfig,
            ),
            use_light_mask_color: read_bool(
                file,
                GENERAL,
                "useLightMaskColor",
                defaults.general.use_light_mask_color,
            ),
            show_magnifier: read_enum(
                file,
                GENERAL,
                "showMagnifier",
                defaults.general.show_magnifier,
                ShowMagnifier::from_kconfig,
            ),
            use_release_to_capture: read_bool(
                file,
                GENERAL,
                "useReleaseToCapture",
                defaults.general.use_release_to_capture,
            ),
            remember_selection_rect: read_enum(
                file,
                GENERAL,
                "rememberSelectionRect",
                defaults.general.remember_selection_rect,
                RememberSelectionRect::from_kconfig,
            ),
            ocr_languages: read_list(
                file,
                GENERAL,
                "ocrLanguages",
                &defaults.general.ocr_languages,
            ),
        };

        let gui = GuiConfigSettings {
            selection_rect: file
                .get_raw(GUI, "selectionRect")
                .and_then(decode_rect)
                .map(RectF::from_array)
                .unwrap_or(defaults.gui.selection_rect),
            capture_on_click: read_bool(file, GUI, "captureOnClick", defaults.gui.capture_on_click),
            include_pointer: read_bool(file, GUI, "includePointer", defaults.gui.include_pointer),
            video_include_pointer: read_bool(
                file,
                GUI,
                "videoIncludePointer",
                defaults.gui.video_include_pointer,
            ),
            video_record_system_audio: read_bool(
                file,
                GUI,
                "videoRecordSystemAudio",
                defaults.gui.video_record_system_audio,
            ),
            video_record_microphone: read_bool(
                file,
                GUI,
                "videoRecordMicrophone",
                defaults.gui.video_record_microphone,
            ),
            include_decorations: read_bool(
                file,
                GUI,
                "includeDecorations",
                defaults.gui.include_decorations,
            ),
            include_shadow: read_bool(file, GUI, "includeShadow", defaults.gui.include_shadow),
            quit_after_save_copy_export: read_bool(
                file,
                GUI,
                "quitAfterSaveCopyExport",
                defaults.gui.quit_after_save_copy_export,
            ),
            capture_delay: read_non_negative_f64(
                file,
                GUI,
                "captureDelay",
                defaults.gui.capture_delay,
            ),
            capture_mode: read_enum(
                file,
                GUI,
                "captureMode",
                defaults.gui.capture_mode,
                capture_mode_from_kconfig,
            ),
        };

        let image_save = ImageSaveSettings {
            image_save_location: read_string(file, IMAGE, "imageSaveLocation", &default_image_url),
            image_compression_quality: read_quality(
                file,
                IMAGE,
                "imageCompressionQuality",
                defaults.image_save.image_compression_quality,
            ),
            preferred_image_format: read_string(
                file,
                IMAGE,
                "preferredImageFormat",
                &defaults.image_save.preferred_image_format,
            )
            .to_lowercase(),
            image_filename_template: read_string(
                file,
                IMAGE,
                "imageFilenameTemplate",
                &defaults.image_save.image_filename_template,
            ),
            last_image_save_location: read_string(
                file,
                IMAGE,
                "lastImageSaveLocation",
                &default_image_url,
            ),
            last_image_save_as_location: read_string(
                file,
                IMAGE,
                "lastImageSaveAsLocation",
                &default_image_url,
            ),
        };

        let video_save = VideoSaveSettings {
            video_save_location: read_string(file, VIDEO, "videoSaveLocation", &default_video_url),
            preferred_video_format: read_enum(
                file,
                VIDEO,
                "preferredVideoFormat",
                defaults.video_save.preferred_video_format,
                video_format_from_kconfig,
            ),
            video_filename_template: read_string(
                file,
                VIDEO,
                "videoFilenameTemplate",
                &defaults.video_save.video_filename_template,
            ),
            last_video_save_location: read_string(
                file,
                VIDEO,
                "lastVideoSaveLocation",
                &default_video_url,
            ),
            last_video_save_as_location: read_string(
                file,
                VIDEO,
                "lastVideoSaveAsLocation",
                &default_video_url,
            ),
        };

        Self {
            general,
            gui,
            image_save,
            video_save,
        }
    }

    /// Write all known keys into a KConfig file using canonical KConfig names
    /// and encodings. Unknown keys/groups are left untouched.
    pub fn apply_to_kconfig(&self, file: &mut KConfigFile) {
        // General
        set_bool(file, GENERAL, "autoSaveImage", self.general.auto_save_image);
        set_enum(
            file,
            GENERAL,
            "clipboardGroup",
            self.general.clipboard_group.as_kconfig(),
        );
        set_bool(file, GENERAL, "closeAfterOcr", self.general.close_after_ocr);
        set_enum(
            file,
            GENERAL,
            "launchAction",
            self.general.launch_action.as_kconfig(),
        );
        set_list(file, GENERAL, "ocrLanguages", &self.general.ocr_languages);
        set_enum(
            file,
            GENERAL,
            "printKeyRunningAction",
            self.general.print_key_running_action.as_kconfig(),
        );
        set_enum(
            file,
            GENERAL,
            "rememberSelectionRect",
            self.general.remember_selection_rect.as_kconfig(),
        );
        set_enum(
            file,
            GENERAL,
            "showMagnifier",
            self.general.show_magnifier.as_kconfig(),
        );
        set_bool(
            file,
            GENERAL,
            "useLightMaskColor",
            self.general.use_light_mask_color,
        );
        set_bool(
            file,
            GENERAL,
            "useReleaseToCapture",
            self.general.use_release_to_capture,
        );

        // GuiConfig
        set_bool(file, GUI, "captureOnClick", self.gui.capture_on_click);
        set_float(file, GUI, "captureDelay", self.gui.capture_delay);
        set_enum(
            file,
            GUI,
            "captureMode",
            capture_mode_as_kconfig(self.gui.capture_mode),
        );
        set_bool(
            file,
            GUI,
            "includeDecorations",
            self.gui.include_decorations,
        );
        set_bool(file, GUI, "includePointer", self.gui.include_pointer);
        set_bool(file, GUI, "includeShadow", self.gui.include_shadow);
        set_bool(
            file,
            GUI,
            "quitAfterSaveCopyExport",
            self.gui.quit_after_save_copy_export,
        );
        set_raw_encoded_string(
            file,
            GUI,
            "selectionRect",
            &encode_rect(self.gui.selection_rect.to_array()),
        );
        set_bool(
            file,
            GUI,
            "videoIncludePointer",
            self.gui.video_include_pointer,
        );
        set_bool(
            file,
            GUI,
            "videoRecordMicrophone",
            self.gui.video_record_microphone,
        );
        set_bool(
            file,
            GUI,
            "videoRecordSystemAudio",
            self.gui.video_record_system_audio,
        );

        // ImageSave
        set_string(
            file,
            IMAGE,
            "imageCompressionQuality",
            &self.image_save.image_compression_quality.to_string(),
        );
        set_string(
            file,
            IMAGE,
            "imageFilenameTemplate",
            &self.image_save.image_filename_template,
        );
        set_string(
            file,
            IMAGE,
            "imageSaveLocation",
            &self.image_save.image_save_location,
        );
        set_string(
            file,
            IMAGE,
            "lastImageSaveAsLocation",
            &self.image_save.last_image_save_as_location,
        );
        set_string(
            file,
            IMAGE,
            "lastImageSaveLocation",
            &self.image_save.last_image_save_location,
        );
        set_string(
            file,
            IMAGE,
            "preferredImageFormat",
            &self.image_save.preferred_image_format,
        );

        // VideoSave
        set_string(
            file,
            VIDEO,
            "lastVideoSaveAsLocation",
            &self.video_save.last_video_save_as_location,
        );
        set_string(
            file,
            VIDEO,
            "lastVideoSaveLocation",
            &self.video_save.last_video_save_location,
        );
        set_enum(
            file,
            VIDEO,
            "preferredVideoFormat",
            video_format_as_kconfig(self.video_save.preferred_video_format),
        );
        set_string(
            file,
            VIDEO,
            "videoFilenameTemplate",
            &self.video_save.video_filename_template,
        );
        set_string(
            file,
            VIDEO,
            "videoSaveLocation",
            &self.video_save.video_save_location,
        );
    }
}

// ---------------------------------------------------------------------------
// KConfig read/write helpers
// ---------------------------------------------------------------------------

fn read_bool(file: &KConfigFile, group: &str, key: &str, default: bool) -> bool {
    match file.get_raw(group, key).map(decode_string).as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}

fn read_string(file: &KConfigFile, group: &str, key: &str, default: &str) -> String {
    file.get_raw(group, key)
        .map(decode_string)
        .unwrap_or_else(|| default.to_string())
}

fn read_list(file: &KConfigFile, group: &str, key: &str, default: &[String]) -> Vec<String> {
    match file.get_raw(group, key) {
        Some(raw) => decode_list(raw),
        None => default.to_vec(),
    }
}

fn read_enum<T: Copy>(
    file: &KConfigFile,
    group: &str,
    key: &str,
    default: T,
    parse: fn(&str) -> Option<T>,
) -> T {
    file.get_raw(group, key)
        .and_then(|raw| parse(&decode_string(raw)))
        .unwrap_or(default)
}

fn read_non_negative_f64(file: &KConfigFile, group: &str, key: &str, default: f64) -> f64 {
    file.get_raw(group, key)
        .and_then(|raw| decode_string(raw).trim().parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(default)
}

fn read_quality(file: &KConfigFile, group: &str, key: &str, default: u32) -> u32 {
    file.get_raw(group, key)
        .and_then(|raw| decode_string(raw).trim().parse::<u32>().ok())
        .map(|value| value.min(100))
        .unwrap_or(default)
}

fn set_bool(file: &mut KConfigFile, group: &str, key: &str, value: bool) {
    file.set_raw(group, key, if value { "true" } else { "false" });
}

fn set_enum(file: &mut KConfigFile, group: &str, key: &str, value: &str) {
    file.set_raw(group, key, value);
}

fn set_float(file: &mut KConfigFile, group: &str, key: &str, value: f64) {
    file.set_raw(group, key, encode_float(value));
}

fn set_string(file: &mut KConfigFile, group: &str, key: &str, value: &str) {
    file.set_raw(group, key, encode_string(value));
}

fn set_list(file: &mut KConfigFile, group: &str, key: &str, values: &[String]) {
    file.set_raw(group, key, encode_list(values));
}

/// For already-encoded non-string values (e.g. RectF) that still need string escaping.
fn set_raw_encoded_string(file: &mut KConfigFile, group: &str, key: &str, raw: &str) {
    file.set_raw(group, key, encode_string(raw));
}

// ---------------------------------------------------------------------------
// SettingsStore: preserves unknown entries and writes atomically
// ---------------------------------------------------------------------------

/// Traduções do primeiro uso (EXP-20): nomes das pastas padrão e prefixos
/// dos templates automáticos. Aplicadas uma única vez e persistidas no
/// `specrustrc`, para que trocar o idioma depois não crie pastas novas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalizedDefaults {
    pub screenshots_folder: String,
    pub screencasts_folder: String,
    pub image_template_prefix: String,
    pub video_template_prefix: String,
}

impl LocalizedDefaults {
    fn folder_or_default<'a>(value: &'a str, fallback: &'a str) -> &'a str {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            fallback
        } else {
            trimmed
        }
    }
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: Option<PathBuf>,
    locations: DefaultLocations,
    file: KConfigFile,
    settings: Settings,
    applied_migrations: Vec<MigrationId>,
}

impl SettingsStore {
    /// Open `specrustrc` (or another KConfig file). A missing file yields defaults.
    pub fn open(path: impl AsRef<Path>, locations: DefaultLocations) -> Result<Self, ConfigError> {
        let path = path.as_ref().to_path_buf();
        let (text, file_created) = match fs::read_to_string(&path) {
            Ok(text) => {
                let created = fs::metadata(&path).ok().and_then(|m| m.created().ok());
                (text, created)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (String::new(), None),
            Err(source) => return Err(ConfigError::Read { path, source }),
        };
        let mut file = KConfigFile::parse(&text);
        let applied_migrations = run_config_migrations(
            &mut file,
            &MigrationContext {
                locations: &locations,
                file_created,
            },
        );
        let settings = Settings::from_kconfig(&file, &locations);
        Ok(Self {
            path: Some(path),
            locations,
            file,
            settings,
            applied_migrations,
        })
    }

    /// Build a store from in-memory KConfig text (no path; use `save_to`).
    pub fn from_text(text: &str, locations: DefaultLocations) -> Self {
        let file = KConfigFile::parse(text);
        let settings = Settings::from_kconfig(&file, &locations);
        Self {
            path: None,
            locations,
            file,
            settings,
            applied_migrations: Vec::new(),
        }
    }

    /// Migrations applied in memory when opening the file (24.02.0 / 24.05.2).
    pub fn applied_migrations(&self) -> &[MigrationId] {
        &self.applied_migrations
    }

    pub fn locations(&self) -> &DefaultLocations {
        &self.locations
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Mutable access to settings (does not write until `save`/`save_to`).
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    pub fn file(&self) -> &KConfigFile {
        &self.file
    }

    /// Mutable access to the preserved KConfig file for groups outside the
    /// typed kcfg schema (e.g. `[ViewerWindow]`).
    pub fn file_mut(&mut self) -> &mut KConfigFile {
        &mut self.file
    }

    /// EXP-20: aplica no primeiro uso os nomes traduzidos das pastas padrão
    /// (`translatedScreenshotsFolder`/`translatedScreencastsFolder`) e os
    /// prefixos traduzidos dos templates (`Captura_de_tela_...`). As chaves
    /// são persistidas no arquivo e nunca sobrescritas depois (`translated
    /// once`), mesmo que o idioma mude. Retorna `true` se algo foi alterado.
    pub fn apply_first_run_localized_defaults(&mut self, localized: &LocalizedDefaults) -> bool {
        let mut changed = false;
        let image_folder =
            LocalizedDefaults::folder_or_default(&localized.screenshots_folder, "Screenshots");
        let video_folder =
            LocalizedDefaults::folder_or_default(&localized.screencasts_folder, "Screencasts");
        let image_prefix =
            LocalizedDefaults::folder_or_default(&localized.image_template_prefix, "Screenshot");
        let video_prefix =
            LocalizedDefaults::folder_or_default(&localized.video_template_prefix, "Screencast");
        if self
            .file
            .get_raw(IMAGE, "translatedScreenshotsFolder")
            .is_none()
        {
            let value = image_folder.to_string();
            set_string(&mut self.file, IMAGE, "translatedScreenshotsFolder", &value);
            changed = true;
        }
        if self
            .file
            .get_raw(VIDEO, "translatedScreencastsFolder")
            .is_none()
        {
            let value = video_folder.to_string();
            set_string(&mut self.file, VIDEO, "translatedScreencastsFolder", &value);
            changed = true;
        }
        if self.file.get_raw(IMAGE, "imageFilenameTemplate").is_none() {
            let template = format!("{image_prefix}_<yyyy><MM><dd>_<HH><mm><ss>");
            set_string(&mut self.file, IMAGE, "imageFilenameTemplate", &template);
            changed = true;
        }
        if self.file.get_raw(VIDEO, "videoFilenameTemplate").is_none() {
            let template = format!("{video_prefix}_<yyyy><MM><dd>_<HH><mm><ss>");
            set_string(&mut self.file, VIDEO, "videoFilenameTemplate", &template);
            changed = true;
        }
        if changed {
            self.settings = Settings::from_kconfig(&self.file, &self.locations);
        }
        changed
    }

    /// Persist to the path passed to `open`.
    pub fn save(&mut self) -> Result<(), ConfigError> {
        let path = self.path.clone().ok_or(ConfigError::NoPath)?;
        self.save_to(path)
    }

    /// Apply typed settings onto the preserved KConfig file and write atomically.
    pub fn save_to(&mut self, path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let path = path.as_ref().to_path_buf();
        // O KQuickImageEditor (`AnnotationConfig`) grava `[Annotations]`
        // diretamente no mesmo `specrustrc` via KConfig, fora do schema
        // tipado. Preserva a versão mais recente do disco para que um save do
        // Rust não sobrescreva preferências de ferramenta alteradas na sessão.
        if let Ok(disk_text) = fs::read_to_string(&path) {
            let disk = KConfigFile::parse(&disk_text);
            if let Some(annotations) = disk.group("Annotations") {
                let group = self.file.group_mut("Annotations");
                group.clear();
                group.extend(annotations.clone());
            }
        }
        self.settings.apply_to_kconfig(&mut self.file);
        let rendered = self.file.render();
        atomic_write(&path, rendered.as_bytes())?;
        self.path = Some(path);
        Ok(())
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), ConfigError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| ConfigError::NoParent(path.to_path_buf()))?;
    fs::create_dir_all(parent).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "specrustrc".to_string());
    // Nome único com O_EXCL e modo 0600 já na criação: nunca segue symlink
    // preexistente, nunca nasce 0644 e não colide entre threads/processos.
    let pid = std::process::id();
    let mut last_error = None;
    for attempt in 0..64u32 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let tmp_path = parent.join(format!(".{file_name}.tmp-{pid}-{nanos}-{attempt}"));
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp_path)
        {
            Ok(file) => file,
            Err(source) if source.kind() == std::io::ErrorKind::AlreadyExists => {
                last_error = Some(source);
                continue;
            }
            Err(source) => {
                return Err(ConfigError::Write {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        let write_result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(source) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(ConfigError::Write {
                path: path.to_path_buf(),
                source,
            });
        }
        return match fs::rename(&tmp_path, path) {
            Ok(()) => Ok(()),
            Err(source) => {
                let _ = fs::remove_file(&tmp_path);
                Err(ConfigError::Write {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
    }
    Err(ConfigError::Write {
        path: path.to_path_buf(),
        source: last_error.unwrap_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "não foi possível criar arquivo temporário único",
            )
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locs() -> DefaultLocations {
        DefaultLocations::new("/home/user/Pictures", "/home/user/Videos")
    }

    fn full_sample() -> &'static str {
        r#"[Annotations]
annotationToolType=6
blurStrength=1
freehandStrokeColor=255,255,255
textFont=Noto Sans,22,-1,0,400,0,0,0,0,0,0,0,0,0,0,1,,0,0

[FutureGroup]
keepMe=1
other=two

[General]
autoSaveImage=true
closeAfterOcr=true
clipboardGroup=PostScreenshotCopyImage
launchAction=UseLastUsedCaptureMode
ocrLanguages=eng,pt_BR
printKeyRunningAction=StartNewInstance
rememberSelectionRect=Always
showMagnifier=ShowMagnifierAlways
useLightMaskColor=true
useReleaseToCapture=true

[GuiConfig]
captureDelay=1.5
captureMode=RectangularRegion
captureOnClick=true
includeDecorations=false
includePointer=true
includeShadow=false
quitAfterSaveCopyExport=true
selectionRect=1.5,2.25,300,400
videoIncludePointer=false
videoRecordMicrophone=true
videoRecordSystemAudio=true

[ImageSave]
imageCompressionQuality=77
imageFilenameTemplate=MinhaFoto_<yyyy>-<MM>-<dd>
imageSaveLocation=file:///home/user/Imagens/
lastImageSaveAsLocation=file:///home/user/Imagens/old/
lastImageSaveLocation=file:///home/user/Imagens/last.png
preferredImageFormat=jpeg
translatedScreenshotsFolder=Capturas de tela

[VideoSave]
lastVideoSaveAsLocation=file:///home/user/Videos/old/
lastVideoSaveLocation=file:///home/user/Videos/last.webm
preferredVideoFormat=MP4_H264
translatedScreencastsFolder=Capturas de vídeo
videoFilenameTemplate=Grava_<yyyy><MM><dd>
videoSaveLocation=file:///home/user/Videos/

[ViewerWindow]
1920x1080 screen: Window-Maximized=true
800x600 screen: Height=570
"#
    }

    #[test]
    fn defaults_match_specrust_kcfg() {
        let s = Settings::defaults(&locs());
        assert_eq!(
            s.general.launch_action,
            LaunchAction::TakeRectangularScreenshot
        );
        assert_eq!(
            s.general.print_key_running_action,
            PrintKeyRunningAction::TakeNewScreenshot
        );
        assert!(!s.general.auto_save_image);
        assert!(!s.general.close_after_ocr);
        assert_eq!(
            s.general.clipboard_group,
            ClipboardGroup::PostScreenshotDoNothing
        );
        assert!(!s.general.use_light_mask_color);
        assert_eq!(
            s.general.show_magnifier,
            ShowMagnifier::ShowMagnifierShiftHeld
        );
        assert!(!s.general.use_release_to_capture);
        assert_eq!(
            s.general.remember_selection_rect,
            RememberSelectionRect::UntilClosed
        );
        assert_eq!(s.general.ocr_languages, vec!["eng".to_string()]);
        assert_eq!(s.gui.selection_rect, RectF::ZERO);
        assert!(!s.gui.capture_on_click);
        assert!(!s.gui.include_pointer);
        assert!(s.gui.video_include_pointer);
        assert!(!s.gui.video_record_system_audio);
        assert!(!s.gui.video_record_microphone);
        assert!(s.gui.include_decorations);
        assert!(s.gui.include_shadow);
        assert!(!s.gui.quit_after_save_copy_export);
        assert_eq!(s.gui.capture_delay, 0.0);
        assert_eq!(s.gui.capture_mode, CaptureMode::AllScreens);
        assert_eq!(
            s.image_save.image_save_location,
            "file:///home/user/Pictures/Screenshots/"
        );
        assert_eq!(s.image_save.image_compression_quality, 90);
        assert_eq!(s.image_save.preferred_image_format, "png");
        assert_eq!(
            s.image_save.image_filename_template,
            "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>"
        );
        assert_eq!(
            s.image_save.last_image_save_location,
            s.image_save.image_save_location
        );
        assert_eq!(
            s.image_save.last_image_save_as_location,
            s.image_save.image_save_location
        );
        assert_eq!(
            s.video_save.video_save_location,
            "file:///home/user/Videos/Screencasts/"
        );
        assert_eq!(s.video_save.preferred_video_format, VideoFormat::WebmVp9);
        assert_eq!(
            s.video_save.video_filename_template,
            "Screencast_<yyyy><MM><dd>_<HH><mm><ss>"
        );
        assert_eq!(
            s.video_save.last_video_save_location,
            s.video_save.video_save_location
        );
        assert_eq!(
            s.video_save.last_video_save_as_location,
            s.video_save.video_save_location
        );
    }

    #[test]
    fn parses_full_sample_file() {
        let file = KConfigFile::parse(full_sample());
        let s = Settings::from_kconfig(&file, &locs());
        assert_eq!(
            s.general.launch_action,
            LaunchAction::UseLastUsedCaptureMode
        );
        assert_eq!(
            s.general.print_key_running_action,
            PrintKeyRunningAction::StartNewInstance
        );
        assert!(s.general.auto_save_image);
        assert!(s.general.close_after_ocr);
        assert_eq!(
            s.general.clipboard_group,
            ClipboardGroup::PostScreenshotCopyImage
        );
        assert!(s.general.use_light_mask_color);
        assert_eq!(s.general.show_magnifier, ShowMagnifier::ShowMagnifierAlways);
        assert!(s.general.use_release_to_capture);
        assert_eq!(
            s.general.remember_selection_rect,
            RememberSelectionRect::Always
        );
        assert_eq!(
            s.general.ocr_languages,
            vec!["eng".to_string(), "pt_BR".to_string()]
        );
        assert_eq!(s.gui.selection_rect, RectF::new(1.5, 2.25, 300.0, 400.0));
        assert!(s.gui.capture_on_click);
        assert!(s.gui.include_pointer);
        assert!(!s.gui.video_include_pointer);
        assert!(s.gui.video_record_system_audio);
        assert!(s.gui.video_record_microphone);
        assert!(!s.gui.include_decorations);
        assert!(!s.gui.include_shadow);
        assert!(s.gui.quit_after_save_copy_export);
        assert_eq!(s.gui.capture_delay, 1.5);
        assert_eq!(s.gui.capture_mode, CaptureMode::RectangularRegion);
        assert_eq!(s.image_save.image_compression_quality, 77);
        assert_eq!(
            s.image_save.image_filename_template,
            "MinhaFoto_<yyyy>-<MM>-<dd>"
        );
        assert_eq!(
            s.image_save.image_save_location,
            "file:///home/user/Imagens/"
        );
        assert_eq!(
            s.image_save.last_image_save_location,
            "file:///home/user/Imagens/last.png"
        );
        assert_eq!(
            s.image_save.last_image_save_as_location,
            "file:///home/user/Imagens/old/"
        );
        assert_eq!(s.image_save.preferred_image_format, "jpeg");
        assert_eq!(
            s.video_save.video_save_location,
            "file:///home/user/Videos/"
        );
        assert_eq!(s.video_save.preferred_video_format, VideoFormat::Mp4H264);
        assert_eq!(s.video_save.video_filename_template, "Grava_<yyyy><MM><dd>");
        assert_eq!(
            s.video_save.last_video_save_location,
            "file:///home/user/Videos/last.webm"
        );
        assert_eq!(
            s.video_save.last_video_save_as_location,
            "file:///home/user/Videos/old/"
        );
    }

    #[test]
    fn missing_or_invalid_values_fall_back_to_defaults() {
        let file = KConfigFile::parse(
            "[General]
autoSaveImage=maybe
clipboardGroup=Nope
ocrLanguages=

[GuiConfig]
captureDelay=-4
captureMode=99
selectionRect=1,2,3

[ImageSave]
imageCompressionQuality=999
preferredImageFormat=JPG
",
        );
        let s = Settings::from_kconfig(&file, &locs());
        assert!(!s.general.auto_save_image);
        assert_eq!(
            s.general.clipboard_group,
            ClipboardGroup::PostScreenshotDoNothing
        );
        assert!(s.general.ocr_languages.is_empty()); // explicit empty list stays empty (OCR fallback handles it)
        assert_eq!(s.gui.capture_delay, 0.0);
        assert_eq!(s.gui.capture_mode, CaptureMode::AllScreens);
        assert_eq!(s.gui.selection_rect, RectF::ZERO);
        assert_eq!(s.image_save.image_compression_quality, 100); // clamped to kcfg max
        assert_eq!(s.image_save.preferred_image_format, "jpg");
    }

    #[test]
    fn legacy_enum_aliases_and_numeric_formats_are_accepted() {
        let file = KConfigFile::parse(
            "[General]
launchAction=UseLastUsedCapturemode
rememberSelectionRect=UntilSpectacleIsClosed

[GuiConfig]
captureMode=5

[VideoSave]
preferredVideoFormat=DefaultFormat
",
        );
        let s = Settings::from_kconfig(&file, &locs());
        assert_eq!(
            s.general.launch_action,
            LaunchAction::UseLastUsedCaptureMode
        );
        assert_eq!(
            s.general.remember_selection_rect,
            RememberSelectionRect::UntilClosed
        );
        assert_eq!(s.gui.capture_mode, CaptureMode::WindowUnderCursor);
        assert_eq!(s.video_save.preferred_video_format, VideoFormat::WebmVp9);
        let file2 = KConfigFile::parse(
            "[VideoSave]
preferredVideoFormat=2
",
        );
        assert_eq!(
            Settings::from_kconfig(&file2, &locs())
                .video_save
                .preferred_video_format,
            VideoFormat::Mp4H264
        );
    }

    #[test]
    fn default_locations_use_persisted_translated_folders_when_location_absent() {
        let file = KConfigFile::parse(
            "[ImageSave]
translatedScreenshotsFolder=Capturas de tela

[VideoSave]
translatedScreencastsFolder=Capturas de vídeo
",
        );
        let s = Settings::from_kconfig(&file, &locs());
        assert_eq!(
            s.image_save.image_save_location,
            "file:///home/user/Pictures/Capturas de tela/"
        );
        assert_eq!(
            s.image_save.last_image_save_location,
            "file:///home/user/Pictures/Capturas de tela/"
        );
        assert_eq!(
            s.video_save.video_save_location,
            "file:///home/user/Videos/Capturas de vídeo/"
        );
        // Explicit location wins over translated folder.
        let file2 = KConfigFile::parse(
            "[ImageSave]
imageSaveLocation=file:///tmp/shots/
translatedScreenshotsFolder=Ignored
",
        );
        let s2 = Settings::from_kconfig(&file2, &locs());
        assert_eq!(s2.image_save.image_save_location, "file:///tmp/shots/");
    }

    #[test]
    fn file_mut_roundtrips_viewer_window_keys() {
        let mut store = SettingsStore::from_text("[Annotations]\ntextFont=Noto Sans\n", locs());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specrustrc");
        store
            .file_mut()
            .set_raw("ViewerWindow", "800x800 screen: Width", "704");
        store
            .file_mut()
            .set_raw("ViewerWindow", "800x800 screen: Height", "560");
        store.save_to(&path).unwrap();
        let reopened = SettingsStore::open(&path, locs()).unwrap();
        assert_eq!(
            reopened
                .file()
                .get_raw("ViewerWindow", "800x800 screen: Width"),
            Some("704")
        );
        assert_eq!(
            reopened
                .file()
                .get_raw("ViewerWindow", "800x800 screen: Height"),
            Some("560")
        );
        assert_eq!(
            reopened.file().get_raw("Annotations", "textFont"),
            Some("Noto Sans")
        );
    }

    #[test]
    fn save_preserves_annotations_written_externally_by_kconfig() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specrustrc");
        fs::write(
            &path,
            "[Annotations]\nfreehandStrokeWidth=37\nrectangleFillColor=17,34,51,128\n\n[General]\nautoSaveImage=false\n",
        )
        .unwrap();
        // Store aberto antes da alteração externa (snapshot antigo em memória).
        let mut store = SettingsStore::from_text("[Annotations]\nfreehandStrokeWidth=1\n", locs());
        store.settings_mut().general.close_after_ocr = true;
        store.save_to(&path).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        let reparsed = KConfigFile::parse(&saved);
        assert_eq!(
            reparsed.get_raw("Annotations", "freehandStrokeWidth"),
            Some("37")
        );
        assert_eq!(
            reparsed.get_raw("Annotations", "rectangleFillColor"),
            Some("17,34,51,128")
        );
        assert_eq!(reparsed.get_raw("General", "closeAfterOcr"), Some("true"));
    }

    #[test]
    fn apply_to_kconfig_writes_canonical_values_and_preserves_unknown_entries() {
        let mut store = SettingsStore::from_text(full_sample(), locs());
        store.settings_mut().general.auto_save_image = false;
        store.settings_mut().general.ocr_languages = vec!["eng".into(), "spa".into()];
        store.settings_mut().image_save.image_filename_template = "Foto <title>_<yyyy>".into();
        store.settings_mut().video_save.preferred_video_format = VideoFormat::Gif;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("specrustrc");
        store.save_to(&path).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        let reparsed = KConfigFile::parse(&saved);
        // Known values canonical:
        assert_eq!(reparsed.get_raw(GENERAL, "autoSaveImage"), Some("false"));
        assert_eq!(reparsed.get_raw(GENERAL, "ocrLanguages"), Some("eng,spa"));
        assert_eq!(reparsed.get_raw(VIDEO, "preferredVideoFormat"), Some("Gif"));
        assert_eq!(
            reparsed.get_raw(IMAGE, "imageFilenameTemplate"),
            Some("Foto <title>_<yyyy>")
        );
        // Unknown groups/keys preserved:
        assert_eq!(
            reparsed.get_raw("Annotations", "annotationToolType"),
            Some("6")
        );
        assert_eq!(
            reparsed.get_raw("Annotations", "textFont"),
            Some("Noto Sans,22,-1,0,400,0,0,0,0,0,0,0,0,0,0,1,,0,0")
        );
        assert_eq!(reparsed.get_raw("FutureGroup", "keepMe"), Some("1"));
        assert_eq!(
            reparsed.get_raw("VideoSave", "translatedScreencastsFolder"),
            Some("Capturas de vídeo")
        );
        assert_eq!(
            reparsed.get_raw("ViewerWindow", "800x600 screen: Height"),
            Some("570")
        );
        // Reload typed settings matches mutations.
        let reloaded = Settings::from_kconfig(&reparsed, &locs());
        assert!(!reloaded.general.auto_save_image);
        assert_eq!(
            reloaded.general.ocr_languages,
            vec!["eng".to_string(), "spa".to_string()]
        );
        assert_eq!(
            reloaded.image_save.image_filename_template,
            "Foto <title>_<yyyy>"
        );
        assert_eq!(reloaded.video_save.preferred_video_format, VideoFormat::Gif);
        assert_eq!(
            reloaded.gui.selection_rect,
            RectF::new(1.5, 2.25, 300.0, 400.0)
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "KConfig grava specrustrc com 0600");
        }
    }

    #[test]
    fn store_open_missing_file_gives_defaults_and_save_creates_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specrustrc");
        let mut store = SettingsStore::open(&path, locs()).unwrap();
        assert_eq!(*store.settings(), Settings::defaults(&locs()));
        store.settings_mut().gui.include_pointer = true;
        store.save().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[General]"));
        assert!(text.contains("includePointer=true"));
        // Reopen preserves value.
        let store2 = SettingsStore::open(&path, locs()).unwrap();
        assert!(store2.settings().gui.include_pointer);
    }

    #[test]
    fn update_info_metadata_is_preserved_across_store_save() {
        let mut store =
            SettingsStore::from_text("[General]\nupdate_info=specrust-6.8.80\nfoo=bar\n", locs());
        assert_eq!(
            store.file().get_raw("General", "update_info"),
            Some("specrust-6.8.80")
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specrustrc");
        store.save_to(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("update_info=specrust-6.8.80"), "{text}");
        assert!(text.contains("foo=bar"), "{text}");
        assert!(text.contains("[General]"), "{text}");
    }

    #[test]
    fn store_from_text_without_path_cannot_save() {
        let mut store = SettingsStore::from_text("", locs());
        assert!(matches!(store.save(), Err(ConfigError::NoPath)));
    }

    #[test]
    fn xdg_user_dirs_parse_localized_paths_and_fallbacks() {
        let dir = tempfile::tempdir().unwrap();
        let config_home = dir.path().join("config");
        let home = dir.path().join("home");
        fs::create_dir_all(&config_home).unwrap();
        fs::write(
            config_home.join("user-dirs.dirs"),
            r#"XDG_DESKTOP_DIR="$HOME/Área de trabalho"
XDG_PICTURES_DIR="$HOME/Imagens"
XDG_VIDEOS_DIR="$HOME/Vídeos"
"#,
        )
        .unwrap();
        let locs = DefaultLocations::from_user_dirs(&config_home, &home);
        assert_eq!(locs.pictures_dir, home.join("Imagens"));
        assert_eq!(locs.videos_dir, home.join("Vídeos"));
        // No file -> fallbacks.
        let empty_config = dir.path().join("empty-config");
        let fallback = DefaultLocations::from_user_dirs(&empty_config, &home);
        assert_eq!(fallback.pictures_dir, home.join("Pictures"));
        assert_eq!(fallback.videos_dir, home.join("Videos"));
    }

    #[test]
    fn url_conversion_helpers() {
        assert_eq!(path_to_file_url(Path::new("/a/b c/")), "file:///a/b c/");
        assert_eq!(path_to_file_url(Path::new("rel/path")), "file:///rel/path");
        assert_eq!(file_url_to_path("file:///a/b c/"), PathBuf::from("/a/b c/"));
        assert_eq!(
            location_url_with_trailing_slash(Path::new("/a/b")),
            "file:///a/b/"
        );
        assert_eq!(
            location_url_with_trailing_slash(Path::new("/a/b/")),
            "file:///a/b/"
        );
    }

    #[test]
    fn settings_serialization_omits_no_unknown_keys_and_writes_template_escapes() {
        let mut store = SettingsStore::from_text(
            r#"[Custom]
keep=\sx\s
"#,
            locs(),
        );
        store.settings_mut().image_save.image_filename_template = " line\nnext ".into();
        let mut file = store.file().clone();
        store.settings().apply_to_kconfig(&mut file);
        assert_eq!(file.get_raw("Custom", "keep"), Some(r"\sx\s"));
        // Leading/trailing spaces of the template are encoded as \s and newline as \n.
        assert_eq!(
            file.get_raw("ImageSave", "imageFilenameTemplate"),
            Some(r"\sline\nnext\s")
        );
        assert_eq!(
            decode_string(file.get_raw("ImageSave", "imageFilenameTemplate").unwrap()),
            " line\nnext "
        );
    }

    #[test]
    fn open_applies_kconf_update_migrations_and_save_persists_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specrustrc");
        std::fs::write(
            &path,
            "[General]\nonLaunchAction=UseLastUsedCapturemode\nrememberLastRectangularRegion=UntilSpectacleIsClosed\n\n[GuiConfig]\nvideoFormat=1\n\n[Save]\ndefaultSaveLocation=file:///old/\ncompressionQuality=70\ndefaultSaveImageFormat=png\nsaveFilenameFormat=Foto_%Y%m%d_%03d\nlastSaveLocation=file:///old/a.png\nlastSaveAsLocation=file:///old/b.png\n",
        )
        .unwrap();

        let mut store = SettingsStore::open(&path, locs()).unwrap();
        assert_eq!(
            store.applied_migrations(),
            &[
                MigrationId::VideoFormat,
                MigrationId::RenameSettings,
                MigrationId::ChangePlaceholderFormat,
            ]
        );
        let s = store.settings();
        assert_eq!(
            s.general.launch_action,
            LaunchAction::UseLastUsedCaptureMode
        );
        assert_eq!(
            s.general.remember_selection_rect,
            RememberSelectionRect::UntilClosed
        );
        assert_eq!(s.image_save.image_save_location, "file:///old/");
        assert_eq!(s.image_save.image_compression_quality, 70);
        assert_eq!(s.image_save.preferred_image_format, "png");
        assert_eq!(
            s.image_save.image_filename_template,
            "Foto_<yyyy><mm><#>_<###>"
        );
        assert_eq!(s.image_save.last_image_save_location, "file:///old/a.png");
        assert_eq!(
            s.image_save.last_image_save_as_location,
            "file:///old/b.png"
        );

        store.save().unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("[Save]"));
        assert!(saved.contains("launchAction=UseLastUsedCaptureMode"));
        assert!(saved.contains("imageFilenameTemplate=Foto_<yyyy><mm><#>_<###>"));
        assert!(saved.contains("imageSaveLocation=file:///old/"));

        let reopened = SettingsStore::open(&path, locs()).unwrap();
        assert!(reopened.applied_migrations().is_empty());
        assert_eq!(
            reopened.settings().image_save.image_filename_template,
            "Foto_<yyyy><mm><#>_<###>"
        );
    }
}

#[cfg(test)]
mod localized_defaults_tests {
    use super::*;

    fn locs() -> DefaultLocations {
        DefaultLocations::new("/home/user/Pictures", "/home/user/Videos")
    }

    #[test]
    fn first_run_localized_defaults_are_persisted_once() {
        let mut store = SettingsStore::from_text("", locs());
        let pt = LocalizedDefaults {
            screenshots_folder: "Capturas de tela".into(),
            screencasts_folder: "Capturas de vídeo".into(),
            image_template_prefix: "Captura_de_tela".into(),
            video_template_prefix: "Gravação_de_tela".into(),
        };
        assert!(store.apply_first_run_localized_defaults(&pt));
        assert_eq!(
            store.settings().image_save.image_save_location,
            "file:///home/user/Pictures/Capturas de tela/"
        );
        assert_eq!(
            store.settings().image_save.image_filename_template,
            "Captura_de_tela_<yyyy><MM><dd>_<HH><mm><ss>"
        );
        assert_eq!(
            store.settings().video_save.video_save_location,
            "file:///home/user/Videos/Capturas de vídeo/"
        );
        assert_eq!(
            store.settings().video_save.video_filename_template,
            "Gravação_de_tela_<yyyy><MM><dd>_<HH><mm><ss>"
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("specrustrc");
        store.save_to(&path).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("translatedScreenshotsFolder=Capturas de tela"));
        assert!(saved.contains("translatedScreencastsFolder=Capturas de vídeo"));
        assert!(
            saved.contains("imageFilenameTemplate=Captura_de_tela_<yyyy><MM><dd>_<HH><mm><ss>")
        );
        assert!(
            saved.contains("videoFilenameTemplate=Gravação_de_tela_<yyyy><MM><dd>_<HH><mm><ss>")
        );
        assert!(saved.contains("imageSaveLocation=file:///home/user/Pictures/Capturas de tela/"));
        assert!(saved.contains("videoSaveLocation=file:///home/user/Videos/Capturas de vídeo/"));

        // "translated once": uma segunda chamada (mesmo com outro idioma) não muda nada.
        let en = LocalizedDefaults {
            screenshots_folder: "Screenshots".into(),
            screencasts_folder: "Screencasts".into(),
            image_template_prefix: "Screenshot".into(),
            video_template_prefix: "Screencast".into(),
        };
        assert!(!store.apply_first_run_localized_defaults(&en));
        assert_eq!(
            store.settings().image_save.image_filename_template,
            "Captura_de_tela_<yyyy><MM><dd>_<HH><mm><ss>"
        );
        let mut reopened = SettingsStore::open(&path, locs()).unwrap();
        assert!(!reopened.apply_first_run_localized_defaults(&en));
        assert_eq!(
            reopened.settings().image_save.image_save_location,
            "file:///home/user/Pictures/Capturas de tela/"
        );
        assert_eq!(
            reopened.settings().video_save.video_save_location,
            "file:///home/user/Videos/Capturas de vídeo/"
        );
        assert_eq!(
            reopened.settings().image_save.image_filename_template,
            "Captura_de_tela_<yyyy><MM><dd>_<HH><mm><ss>"
        );
    }

    #[test]
    fn explicit_template_and_location_are_not_overwritten() {
        let mut store = SettingsStore::from_text(
            "[ImageSave]\nimageSaveLocation=file:///tmp/custom/\nimageFilenameTemplate=Custom\n",
            locs(),
        );
        let pt = LocalizedDefaults {
            screenshots_folder: "Capturas de tela".into(),
            screencasts_folder: "Capturas de vídeo".into(),
            image_template_prefix: "Captura_de_tela".into(),
            video_template_prefix: "Gravação_de_tela".into(),
        };
        assert!(store.apply_first_run_localized_defaults(&pt));
        assert_eq!(
            store.settings().image_save.image_save_location,
            "file:///tmp/custom/"
        );
        assert_eq!(
            store.settings().image_save.image_filename_template,
            "Custom"
        );
        // Vídeo sem chaves explícitas recebe os defaults localizados.
        assert_eq!(
            store.settings().video_save.video_filename_template,
            "Gravação_de_tela_<yyyy><MM><dd>_<HH><mm><ss>"
        );
    }

    #[test]
    fn atomic_write_ignores_preexisting_temp_symlink_and_creates_mode_0600() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = std::env::temp_dir().join(format!(
            "specrust-config-atomic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("specrustrc");
        let sentinel = dir.join("sentinel");
        fs::write(&sentinel, b"intacto").unwrap();
        // Nome previsível da implementação anterior: symlink não deve ser seguido.
        symlink(
            &sentinel,
            dir.join(format!(".specrustrc.tmp-{}", std::process::id())),
        )
        .unwrap();

        let mut store = SettingsStore::open(&path, locs()).unwrap();
        store.settings_mut().general.launch_action = LaunchAction::UseLastUsedCaptureMode;
        for _ in 0..3 {
            store.save().unwrap();
        }
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "intacto");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            SettingsStore::open(&path, locs())
                .unwrap()
                .settings()
                .general
                .launch_action,
            LaunchAction::UseLastUsedCaptureMode
        );
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                // O symlink preexistente é deixado intacto por design.
                if entry.file_type().ok()?.is_symlink() {
                    return None;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                name.contains(".tmp-").then_some(name)
            })
            .collect();
        assert!(
            leftovers.is_empty(),
            "temporários não limpos: {leftovers:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
