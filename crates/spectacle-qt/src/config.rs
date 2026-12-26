//! Estado compartilhado de configuração para a ponte QML (F3).
//!
//! O `spectacle-config` guarda o `SettingsStore` KConfig-compatible; este
//! módulo mantém uma instância única por thread (a UI roda na thread principal)
//! compartilhada entre o singleton QML `Settings` e o `SelectionEditor`.
#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::path::PathBuf;

use spectacle_config::{
    CaptureMode, ClipboardGroup as ConfigClipboardGroup, DefaultLocations, LaunchAction,
    LocalizedDefaults, PrintKeyRunningAction, RectF as ConfigRectF,
    RememberSelectionRect as ConfigRemember, Settings, SettingsStore,
    ShowMagnifier as ConfigShowMagnifier,
};
use spectacle_domain::VideoFormat;
use spectacle_domain::geometry::RectF;
use spectacle_domain::selection::{RememberSelectionRect, SelectionSettings, ShowMagnifierMode};

thread_local! {
    static STORE: RefCell<Option<SettingsStore>> = const { RefCell::new(None) };
}

/// Caminho do `spectaclerc`: `SPECTACLE_CONFIG` (override de teste) ou
/// `$XDG_CONFIG_HOME/spectaclerc` / `$HOME/.config/spectaclerc`.
pub fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("SPECTACLE_CONFIG") {
        return PathBuf::from(path);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    config_home.join("spectaclerc")
}

/// Acessa o `SettingsStore` da thread, abrindo-o na primeira chamada.
pub fn with_store<R>(f: impl FnOnce(&mut SettingsStore) -> R) -> R {
    STORE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let path = config_path();
            let locations = DefaultLocations::from_env();
            let mut store = SettingsStore::open(&path, locations.clone())
                .unwrap_or_else(|_| SettingsStore::from_text("", locations));
            let localized = LocalizedDefaults {
                screenshots_folder: crate::i18n::tr("translatable folder name", "Screenshots"),
                screencasts_folder: crate::i18n::tr("translatable folder name", "Screencasts"),
                image_template_prefix: crate::i18n::tr(
                    "part of default image filename template",
                    "Screenshot",
                ),
                video_template_prefix: crate::i18n::tr(
                    "part of default video filename template",
                    "Screencast",
                ),
            };
            if store.apply_first_run_localized_defaults(&localized) {
                let _ = store.save();
            }
            *slot = Some(store);
        }
        f(slot.as_mut().expect("store initialized"))
    })
}

/// Cópia serializada da configuração atual.
pub fn load_settings() -> Settings {
    with_store(|store| store.settings().clone())
}

/// Salva o `spectaclerc` (escrita atômica 0600 do `spectacle-config`).
pub fn save() -> Result<(), String> {
    with_store(|store| store.save().map_err(|e| e.to_string()))
}

pub fn rect_from_config(rect: ConfigRectF) -> RectF {
    RectF::new(rect.x, rect.y, rect.width, rect.height)
}

pub fn rect_to_config(rect: RectF) -> ConfigRectF {
    ConfigRectF::new(rect.x, rect.y, rect.width, rect.height)
}

pub fn show_magnifier_from_config(mode: ConfigShowMagnifier) -> ShowMagnifierMode {
    match mode {
        ConfigShowMagnifier::ShowMagnifierNever => ShowMagnifierMode::Never,
        ConfigShowMagnifier::ShowMagnifierAlways => ShowMagnifierMode::Always,
        ConfigShowMagnifier::ShowMagnifierShiftHeld => ShowMagnifierMode::ShiftHeld,
    }
}

pub fn show_magnifier_to_config(mode: ShowMagnifierMode) -> ConfigShowMagnifier {
    match mode {
        ShowMagnifierMode::Never => ConfigShowMagnifier::ShowMagnifierNever,
        ShowMagnifierMode::Always => ConfigShowMagnifier::ShowMagnifierAlways,
        ShowMagnifierMode::ShiftHeld => ConfigShowMagnifier::ShowMagnifierShiftHeld,
    }
}

pub fn show_magnifier_to_i32(mode: ConfigShowMagnifier) -> i32 {
    match mode {
        ConfigShowMagnifier::ShowMagnifierNever => 0,
        ConfigShowMagnifier::ShowMagnifierAlways => 1,
        ConfigShowMagnifier::ShowMagnifierShiftHeld => 2,
    }
}

pub fn show_magnifier_from_i32(value: i32) -> Option<ConfigShowMagnifier> {
    match value {
        0 => Some(ConfigShowMagnifier::ShowMagnifierNever),
        1 => Some(ConfigShowMagnifier::ShowMagnifierAlways),
        2 => Some(ConfigShowMagnifier::ShowMagnifierShiftHeld),
        _ => None,
    }
}

pub fn remember_from_config(mode: ConfigRemember) -> RememberSelectionRect {
    match mode {
        ConfigRemember::Never => RememberSelectionRect::Never,
        ConfigRemember::Always => RememberSelectionRect::Always,
        ConfigRemember::UntilClosed => RememberSelectionRect::UntilClosed,
    }
}

pub fn remember_to_config(mode: RememberSelectionRect) -> ConfigRemember {
    match mode {
        RememberSelectionRect::Never => ConfigRemember::Never,
        RememberSelectionRect::Always => ConfigRemember::Always,
        RememberSelectionRect::UntilClosed => ConfigRemember::UntilClosed,
    }
}

pub fn remember_to_i32(mode: ConfigRemember) -> i32 {
    match mode {
        ConfigRemember::Never => 0,
        ConfigRemember::Always => 1,
        ConfigRemember::UntilClosed => 2,
    }
}

pub fn remember_from_i32(value: i32) -> Option<ConfigRemember> {
    match value {
        0 => Some(ConfigRemember::Never),
        1 => Some(ConfigRemember::Always),
        2 => Some(ConfigRemember::UntilClosed),
        _ => None,
    }
}

pub fn launch_action_to_i32(action: LaunchAction) -> i32 {
    match action {
        LaunchAction::TakeRectangularScreenshot => 0,
        LaunchAction::TakeFullscreenScreenshot => 1,
        LaunchAction::UseLastUsedCaptureMode => 2,
        LaunchAction::DoNotTakeScreenshot => 3,
    }
}

pub fn launch_action_from_i32(value: i32) -> Option<LaunchAction> {
    match value {
        0 => Some(LaunchAction::TakeRectangularScreenshot),
        1 => Some(LaunchAction::TakeFullscreenScreenshot),
        2 => Some(LaunchAction::UseLastUsedCaptureMode),
        3 => Some(LaunchAction::DoNotTakeScreenshot),
        _ => None,
    }
}

pub fn print_key_to_i32(action: PrintKeyRunningAction) -> i32 {
    match action {
        PrintKeyRunningAction::TakeNewScreenshot => 0,
        PrintKeyRunningAction::StartNewInstance => 1,
        PrintKeyRunningAction::FocusWindow => 2,
    }
}

pub fn print_key_from_i32(value: i32) -> Option<PrintKeyRunningAction> {
    match value {
        0 => Some(PrintKeyRunningAction::TakeNewScreenshot),
        1 => Some(PrintKeyRunningAction::StartNewInstance),
        2 => Some(PrintKeyRunningAction::FocusWindow),
        _ => None,
    }
}

pub fn clipboard_group_to_i32(group: ConfigClipboardGroup) -> i32 {
    match group {
        ConfigClipboardGroup::PostScreenshotDoNothing => 0,
        ConfigClipboardGroup::PostScreenshotCopyImage => 1,
        ConfigClipboardGroup::PostScreenshotCopyLocation => 2,
    }
}

pub fn clipboard_group_from_i32(value: i32) -> Option<ConfigClipboardGroup> {
    match value {
        0 => Some(ConfigClipboardGroup::PostScreenshotDoNothing),
        1 => Some(ConfigClipboardGroup::PostScreenshotCopyImage),
        2 => Some(ConfigClipboardGroup::PostScreenshotCopyLocation),
        _ => None,
    }
}

pub fn capture_mode_to_i32(mode: CaptureMode) -> i32 {
    match mode {
        CaptureMode::RectangularRegion => 0,
        CaptureMode::AllScreens => 1,
        CaptureMode::AllScreensScaled => 2,
        CaptureMode::CurrentScreen => 3,
        CaptureMode::ActiveWindow => 4,
        CaptureMode::WindowUnderCursor => 5,
        CaptureMode::FullScreen => 6,
    }
}

pub fn capture_mode_from_i32(value: i32) -> Option<CaptureMode> {
    match value {
        0 => Some(CaptureMode::RectangularRegion),
        1 => Some(CaptureMode::AllScreens),
        2 => Some(CaptureMode::AllScreensScaled),
        3 => Some(CaptureMode::CurrentScreen),
        4 => Some(CaptureMode::ActiveWindow),
        5 => Some(CaptureMode::WindowUnderCursor),
        6 => Some(CaptureMode::FullScreen),
        _ => None,
    }
}

pub fn video_format_to_i32(format: VideoFormat) -> i32 {
    match format {
        VideoFormat::WebmVp9 => 1,
        VideoFormat::Mp4H264 => 2,
        VideoFormat::WebP => 4,
        VideoFormat::Gif => 8,
    }
}

pub fn video_format_from_i32(value: i32) -> Option<VideoFormat> {
    match value {
        1 => Some(VideoFormat::WebmVp9),
        2 => Some(VideoFormat::Mp4H264),
        4 => Some(VideoFormat::WebP),
        8 => Some(VideoFormat::Gif),
        _ => None,
    }
}

/// Snapshot das configurações lidas pelo `SelectionEditor`.
pub fn selection_settings() -> SelectionSettings {
    with_store(|store| {
        let settings = store.settings();
        SelectionSettings {
            show_magnifier: show_magnifier_from_config(settings.general.show_magnifier),
            use_release_to_capture: settings.general.use_release_to_capture,
            remember_selection_rect: remember_from_config(settings.general.remember_selection_rect),
        }
    })
}

pub fn remembered_selection_rect() -> RectF {
    with_store(|store| rect_from_config(store.settings().gui.selection_rect))
}

/// Persiste a região lembrada (`rememberSelectionRect == Always`).
pub fn store_remembered_selection_rect(rect: RectF) {
    with_store(|store| {
        store.settings_mut().gui.selection_rect = rect_to_config(rect);
    });
    let _ = save();
}

/// Chave de `[ViewerWindow]` usada pelo `KWindowConfig` do C++: o tamanho é
/// armazenado por tela no formato `"<L>x<A> screen: Width/Height"`.
fn viewer_window_key(screen_width: i32, screen_height: i32, suffix: &str) -> String {
    format!("{screen_width}x{screen_height} screen: {suffix}")
}

/// Lê o tamanho salvo da janela do viewer em `[ViewerWindow]` para a tela
/// informada (mesmas chaves que `KWindowConfig` usa no C++). Há fallback para
/// chaves antigas `Width`/`Height` sem prefixo de tela.
pub fn viewer_window_size(screen_width: i32, screen_height: i32) -> Option<(i32, i32)> {
    with_store(|store| {
        let file = store.file();
        let read = |suffix: &str, fallback: &str| -> Option<i32> {
            let key = viewer_window_key(screen_width, screen_height, suffix);
            file.get_raw("ViewerWindow", &key)
                .or_else(|| file.get_raw("ViewerWindow", fallback))
                .and_then(|raw| raw.trim().parse::<i32>().ok())
        };
        let width = read("Width", "Width")?;
        let height = read("Height", "Height")?;
        if width > 0 && height > 0 {
            Some((width, height))
        } else {
            None
        }
    })
}

/// Salva o tamanho atual da janela do viewer em `[ViewerWindow]` no formato
/// do `KWindowConfig`, preservando as demais chaves/grupos do `spectaclerc`.
pub fn store_viewer_window_size(screen_width: i32, screen_height: i32, width: i32, height: i32) {
    if screen_width <= 0 || screen_height <= 0 || width <= 0 || height <= 0 {
        return;
    }
    with_store(|store| {
        let file = store.file_mut();
        let width_key = viewer_window_key(screen_width, screen_height, "Width");
        let height_key = viewer_window_key(screen_width, screen_height, "Height");
        file.set_raw("ViewerWindow", &width_key, width.to_string());
        file.set_raw("ViewerWindow", &height_key, height.to_string());
    });
    let _ = save();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_i32_roundtrips_for_qml() {
        for mode in [
            CaptureMode::RectangularRegion,
            CaptureMode::AllScreens,
            CaptureMode::AllScreensScaled,
            CaptureMode::CurrentScreen,
            CaptureMode::ActiveWindow,
            CaptureMode::WindowUnderCursor,
            CaptureMode::FullScreen,
        ] {
            assert_eq!(capture_mode_from_i32(capture_mode_to_i32(mode)), Some(mode));
        }
        assert_eq!(capture_mode_from_i32(7), None);
        for format in [
            VideoFormat::WebmVp9,
            VideoFormat::Mp4H264,
            VideoFormat::WebP,
            VideoFormat::Gif,
        ] {
            assert_eq!(
                video_format_from_i32(video_format_to_i32(format)),
                Some(format)
            );
        }
        assert_eq!(video_format_from_i32(3), None);
        for value in 0..=2 {
            let show = show_magnifier_from_i32(value).unwrap();
            assert_eq!(show_magnifier_to_i32(show), value);
            assert_eq!(
                show_magnifier_to_i32(show_magnifier_to_config(show_magnifier_from_config(show))),
                value
            );
            let remember = remember_from_i32(value).unwrap();
            assert_eq!(remember_to_i32(remember), value);
            assert_eq!(
                remember_to_i32(remember_to_config(remember_from_config(remember))),
                value
            );
        }
        assert_eq!(show_magnifier_from_i32(3), None);
        assert_eq!(remember_from_i32(-1), None);
        for value in 0..=2 {
            let group = clipboard_group_from_i32(value).unwrap();
            assert_eq!(clipboard_group_to_i32(group), value);
        }
        assert_eq!(clipboard_group_from_i32(3), None);
    }

    #[test]
    fn config_rect_roundtrip() {
        let rect = RectF::new(10.5, -20.25, 300.0, 200.75);
        let config_rect = rect_to_config(rect);
        assert_eq!(rect_from_config(config_rect), rect);
    }
}
