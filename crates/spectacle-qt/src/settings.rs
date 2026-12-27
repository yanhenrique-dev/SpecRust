//! Singleton QML `Settings` (porta da ponte F1, promovida a `spectacle-qt`).
//!
//! Todos os setters escrevem imediatamente no `SettingsStore` compartilhado
//! (`crate::config`), mantendo o `spectaclerc` compatível com o C++.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, TimeZone, Utc};
use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QRectF, QString, QStringList};
use spectacle_config::{DefaultLocations, Settings as ConfigSettings};
use spectacle_domain::DateTimeFormatter;
use spectacle_domain::filename::FILENAME_PLACEHOLDERS;
use spectacle_domain::format_filename;
use spectacle_domain::geometry::RectF;
use spectacle_export::ImageFormat;

use crate::config;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qrectf.h");
        type QRectF = cxx_qt_lib::QRectF;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/core_factory.h");
        #[cxx_name = "spectacle_qt_register_settings"]
        fn register_settings(settings: usize);
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/qlocale_shim.h");
        fn qt_format_date_token(msecs_since_epoch: i64, token: &QString) -> QString;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/export_shim.h");
        #[cxx_name = "spectacle_qt_export_image_format_supported"]
        fn image_format_supported(format: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_image_format_supports_quality"]
        fn image_format_supports_quality(format: &QString) -> bool;
    }

    #[qenum(Settings)]
    enum ShowMagnifier {
        ShowMagnifierNever,
        ShowMagnifierAlways,
        ShowMagnifierShiftHeld,
    }

    #[qenum(Settings)]
    enum RememberSelectionRect {
        Never,
        Always,
        UntilClosed,
    }

    #[qenum(Settings)]
    enum ClipboardGroup {
        PostScreenshotDoNothing,
        PostScreenshotCopyImage,
        PostScreenshotCopyLocation,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, autoSaveImage, READ, WRITE = write_auto_save_image, NOTIFY)]
        #[qproperty(bool, includePointer, READ, WRITE = write_include_pointer, NOTIFY)]
        #[qproperty(bool, includeDecorations, READ, WRITE = write_include_decorations, NOTIFY)]
        #[qproperty(bool, includeShadow, READ, WRITE = write_include_shadow, NOTIFY)]
        #[qproperty(bool, useLightMaskColor, READ, WRITE = write_use_light_mask_color, NOTIFY)]
        #[qproperty(bool, useReleaseToCapture, READ, WRITE = write_use_release_to_capture, NOTIFY)]
        #[qproperty(bool, quitAfterSaveCopyExport, READ, WRITE = write_quit_after_save_copy_export, NOTIFY)]
        #[qproperty(bool, captureOnClick, READ, WRITE = write_capture_on_click, NOTIFY)]
        #[qproperty(f64, captureDelay, READ, WRITE = write_capture_delay, NOTIFY)]
        #[qproperty(i32, captureMode, READ, WRITE = write_capture_mode, NOTIFY)]
        #[qproperty(i32, showMagnifier, READ, WRITE = write_show_magnifier, NOTIFY)]
        #[qproperty(i32, rememberSelectionRect, READ, WRITE = write_remember_selection_rect, NOTIFY)]
        #[qproperty(QRectF, selectionRect, READ, WRITE = write_selection_rect, NOTIFY)]
        #[qproperty(QString, imageFilenameTemplate, READ, WRITE = write_image_filename_template, NOTIFY)]
        #[qproperty(QString, filenamePreview, READ, NOTIFY)]
        #[qproperty(bool, videoIncludePointer, READ, WRITE = write_video_include_pointer, NOTIFY)]
        #[qproperty(bool, videoRecordSystemAudio, READ, WRITE = write_video_record_system_audio, NOTIFY)]
        #[qproperty(bool, videoRecordMicrophone, READ, WRITE = write_video_record_microphone, NOTIFY)]
        #[qproperty(i32, preferredVideoFormat, READ, WRITE = write_preferred_video_format, NOTIFY)]
        #[qproperty(i32, clipboardGroup, READ, WRITE = write_clipboard_group, NOTIFY)]
        #[qproperty(bool, closeAfterOcr, READ, WRITE = write_close_after_ocr, NOTIFY)]
        #[qproperty(QStringList, ocrLanguages, READ, WRITE = write_ocr_languages, NOTIFY)]
        #[qproperty(i32, launchAction, READ, WRITE = write_launch_action, NOTIFY)]
        #[qproperty(i32, printKeyRunningAction, READ, WRITE = write_print_key_running_action, NOTIFY)]
        #[qproperty(QString, imageSaveLocation, READ, WRITE = write_image_save_location, NOTIFY)]
        #[qproperty(i32, imageCompressionQuality, READ, WRITE = write_image_compression_quality, NOTIFY)]
        #[qproperty(QString, preferredImageFormat, READ, WRITE = write_preferred_image_format, NOTIFY)]
        #[qproperty(QString, imageSavePreview, READ, NOTIFY)]
        #[qproperty(QString, videoSaveLocation, READ, WRITE = write_video_save_location, NOTIFY)]
        #[qproperty(QString, videoFilenameTemplate, READ, WRITE = write_video_filename_template, NOTIFY)]
        #[qproperty(QString, videoSavePreview, READ, NOTIFY)]
        type Settings = super::SettingsRust;

        #[qinvokable]
        #[cxx_name = "writeAutoSaveImage"]
        fn write_auto_save_image(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeIncludePointer"]
        fn write_include_pointer(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeIncludeDecorations"]
        fn write_include_decorations(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeIncludeShadow"]
        fn write_include_shadow(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeUseLightMaskColor"]
        fn write_use_light_mask_color(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeUseReleaseToCapture"]
        fn write_use_release_to_capture(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeQuitAfterSaveCopyExport"]
        fn write_quit_after_save_copy_export(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeCaptureOnClick"]
        fn write_capture_on_click(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeCaptureDelay"]
        fn write_capture_delay(self: Pin<&mut Self>, value: f64);

        #[qinvokable]
        #[cxx_name = "writeCaptureMode"]
        fn write_capture_mode(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writeShowMagnifier"]
        fn write_show_magnifier(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writeRememberSelectionRect"]
        fn write_remember_selection_rect(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writeSelectionRect"]
        fn write_selection_rect(self: Pin<&mut Self>, value: &QRectF);

        #[qinvokable]
        #[cxx_name = "writeImageFilenameTemplate"]
        fn write_image_filename_template(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "writeVideoIncludePointer"]
        fn write_video_include_pointer(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeVideoRecordSystemAudio"]
        fn write_video_record_system_audio(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeVideoRecordMicrophone"]
        fn write_video_record_microphone(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writePreferredVideoFormat"]
        fn write_preferred_video_format(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writeClipboardGroup"]
        fn write_clipboard_group(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writeCloseAfterOcr"]
        fn write_close_after_ocr(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "writeOcrLanguages"]
        fn write_ocr_languages(self: Pin<&mut Self>, value: &QStringList);

        #[qinvokable]
        #[cxx_name = "writeLaunchAction"]
        fn write_launch_action(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writePrintKeyRunningAction"]
        fn write_print_key_running_action(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writeImageSaveLocation"]
        fn write_image_save_location(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "writeImageCompressionQuality"]
        fn write_image_compression_quality(self: Pin<&mut Self>, value: i32);

        #[qinvokable]
        #[cxx_name = "writePreferredImageFormat"]
        fn write_preferred_image_format(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "writeVideoSaveLocation"]
        fn write_video_save_location(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "writeVideoFilenameTemplate"]
        fn write_video_filename_template(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "imageFormatSupported"]
        fn image_format_supported_qml(&self, format: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "imageFormatSupportsQuality"]
        fn image_format_supports_quality_qml(&self, format: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "imageFormatExtension"]
        fn image_format_extension(&self, format: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "videoFormatExtension"]
        fn video_format_extension(&self, format: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "filenamePlaceholders"]
        fn filename_placeholders(&self, show_extras: bool) -> QStringList;

        #[qinvokable]
        #[cxx_name = "defaultImageSaveLocation"]
        fn default_image_save_location(&self) -> QString;

        #[qinvokable]
        #[cxx_name = "defaultVideoSaveLocation"]
        fn default_video_save_location(&self) -> QString;

        #[qinvokable]
        #[cxx_name = "isWaylandSession"]
        fn is_wayland_session(&self) -> bool;

        #[qinvokable]
        #[cxx_name = "saveNow"]
        fn save_now(&self) -> bool;

        #[qinvokable]
        #[cxx_name = "previewForAt"]
        fn preview_for_at(&self, template_string: &QString, msecs_since_epoch: i64) -> QString;
    }

    impl cxx_qt::Initialize for Settings {}
}

pub(crate) struct QtLocaleDateFormatter;

impl DateTimeFormatter for QtLocaleDateFormatter {
    fn format_token(&self, timestamp: &DateTime<Utc>, token: &str) -> Option<String> {
        let token_q = QString::from(token);
        let formatted = qobject::qt_format_date_token(timestamp.timestamp_millis(), &token_q);
        Some(String::from(formatted))
    }
}

/// Timestamp de exemplo do golden do F1 (2019-03-22T20:43:25.123Z).
pub const PREVIEW_GOLDEN_MS: i64 = 1_553_287_405_123;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Pacote de nome com título `Spectacle` (basename, sem extensão), como o
/// preview da F1. `msecs_since_epoch` em UTC.
pub fn preview_for(template: &str, msecs_since_epoch: i64) -> String {
    let Some(timestamp) = Utc.timestamp_millis_opt(msecs_since_epoch).single() else {
        return String::new();
    };
    let mut no_files = |_path: &std::path::Path| Vec::<String>::new();
    format_filename(
        template,
        Some(timestamp),
        Some("Spectacle"),
        None,
        &QtLocaleDateFormatter,
        &mut no_files,
    )
}

pub fn image_extension(format: &str) -> String {
    ImageFormat::from_name(format)
        .map(|format| format.preferred_extension().to_string())
        .unwrap_or_else(|| "png".to_string())
}

pub fn video_extension(format: i32) -> &'static str {
    match format {
        2 => "mp4",
        4 => "webp",
        8 => "gif",
        _ => "webm",
    }
}

fn preview_with_extension(template: &str, extension: &str, msecs_since_epoch: i64) -> String {
    let full = if extension.is_empty() {
        template.to_string()
    } else {
        format!("{template}.{extension}")
    };
    preview_for(&full, msecs_since_epoch)
}

#[allow(non_snake_case)]
pub struct SettingsRust {
    pub autoSaveImage: bool,
    pub includePointer: bool,
    pub includeDecorations: bool,
    pub includeShadow: bool,
    pub useLightMaskColor: bool,
    pub useReleaseToCapture: bool,
    pub quitAfterSaveCopyExport: bool,
    pub captureOnClick: bool,
    pub captureDelay: f64,
    pub captureMode: i32,
    pub showMagnifier: i32,
    pub rememberSelectionRect: i32,
    pub selectionRect: QRectF,
    pub imageFilenameTemplate: QString,
    pub filenamePreview: QString,
    pub videoIncludePointer: bool,
    pub videoRecordSystemAudio: bool,
    pub videoRecordMicrophone: bool,
    pub preferredVideoFormat: i32,
    pub clipboardGroup: i32,
    pub closeAfterOcr: bool,
    pub ocrLanguages: QStringList,
    pub launchAction: i32,
    pub printKeyRunningAction: i32,
    pub imageSaveLocation: QString,
    pub imageCompressionQuality: i32,
    pub preferredImageFormat: QString,
    pub imageSavePreview: QString,
    pub videoSaveLocation: QString,
    pub videoFilenameTemplate: QString,
    pub videoSavePreview: QString,
}

impl Default for SettingsRust {
    fn default() -> Self {
        let settings = config::load_settings();
        let template = settings.image_save.image_filename_template.clone();
        let now = now_ms();
        let preview = preview_for(&template, now);
        let image_preview = preview_with_extension(
            &template,
            &image_extension(&settings.image_save.preferred_image_format),
            now,
        );
        let video_template = settings.video_save.video_filename_template.clone();
        let video_preview = preview_with_extension(
            &video_template,
            video_extension(config::video_format_to_i32(
                settings.video_save.preferred_video_format,
            )),
            now,
        );
        let stored_rect = config::rect_from_config(settings.gui.selection_rect);
        Self {
            autoSaveImage: settings.general.auto_save_image,
            includePointer: settings.gui.include_pointer,
            includeDecorations: settings.gui.include_decorations,
            includeShadow: settings.gui.include_shadow,
            useLightMaskColor: settings.general.use_light_mask_color,
            useReleaseToCapture: settings.general.use_release_to_capture,
            quitAfterSaveCopyExport: settings.gui.quit_after_save_copy_export,
            captureOnClick: settings.gui.capture_on_click,
            captureDelay: settings.gui.capture_delay,
            captureMode: config::capture_mode_to_i32(settings.gui.capture_mode),
            showMagnifier: config::show_magnifier_to_i32(settings.general.show_magnifier),
            rememberSelectionRect: config::remember_to_i32(
                settings.general.remember_selection_rect,
            ),
            selectionRect: QRectF::new(
                stored_rect.x,
                stored_rect.y,
                stored_rect.width,
                stored_rect.height,
            ),
            imageFilenameTemplate: QString::from(template.as_str()),
            filenamePreview: QString::from(preview.as_str()),
            videoIncludePointer: settings.gui.video_include_pointer,
            videoRecordSystemAudio: settings.gui.video_record_system_audio,
            videoRecordMicrophone: settings.gui.video_record_microphone,
            preferredVideoFormat: config::video_format_to_i32(
                settings.video_save.preferred_video_format,
            ),
            clipboardGroup: config::clipboard_group_to_i32(settings.general.clipboard_group),
            closeAfterOcr: settings.general.close_after_ocr,
            ocrLanguages: strings_to_qstringlist(&settings.general.ocr_languages),
            launchAction: config::launch_action_to_i32(settings.general.launch_action),
            printKeyRunningAction: config::print_key_to_i32(
                settings.general.print_key_running_action,
            ),
            imageSaveLocation: QString::from(settings.image_save.image_save_location.as_str()),
            imageCompressionQuality: settings.image_save.image_compression_quality as i32,
            preferredImageFormat: QString::from(
                settings.image_save.preferred_image_format.as_str(),
            ),
            imageSavePreview: QString::from(image_preview.as_str()),
            videoSaveLocation: QString::from(settings.video_save.video_save_location.as_str()),
            videoFilenameTemplate: QString::from(video_template.as_str()),
            videoSavePreview: QString::from(video_preview.as_str()),
        }
    }
}

fn strings_to_qstringlist(values: &[String]) -> QStringList {
    let qstrings: Vec<QString> = values
        .iter()
        .map(|value| QString::from(value.as_str()))
        .collect();
    qstrings.iter().collect()
}

fn qstringlist_to_strings(values: &QStringList) -> Vec<String> {
    values.iter().map(String::from).collect()
}

impl cxx_qt::Initialize for qobject::Settings {
    fn initialize(mut self: Pin<&mut Self>) {
        let owner = {
            let pinned: Pin<&mut cxx_qt::QObject> = self.as_mut().upcast_pin();
            let obj: &cxx_qt::QObject = &pinned;
            obj as *const cxx_qt::QObject as usize
        };
        qobject::register_settings(owner);
    }
}

macro_rules! bool_setter {
    ($fn_name:ident, $prop:ident, $signal:ident, $group:ident, $field:ident) => {
        pub fn $fn_name(mut self: Pin<&mut Self>, value: bool) {
            config::with_store(|store| {
                store.settings_mut().$group.$field = value;
            });
            if *self.$prop() != value {
                self.as_mut().rust_mut().$prop = value;
                self.as_mut().$signal();
            }
        }
    };
}

impl qobject::Settings {
    bool_setter!(
        write_auto_save_image,
        autoSaveImage,
        autoSaveImage_changed,
        general,
        auto_save_image
    );
    bool_setter!(
        write_include_pointer,
        includePointer,
        includePointer_changed,
        gui,
        include_pointer
    );
    bool_setter!(
        write_include_decorations,
        includeDecorations,
        includeDecorations_changed,
        gui,
        include_decorations
    );
    bool_setter!(
        write_include_shadow,
        includeShadow,
        includeShadow_changed,
        gui,
        include_shadow
    );
    bool_setter!(
        write_use_light_mask_color,
        useLightMaskColor,
        useLightMaskColor_changed,
        general,
        use_light_mask_color
    );
    bool_setter!(
        write_use_release_to_capture,
        useReleaseToCapture,
        useReleaseToCapture_changed,
        general,
        use_release_to_capture
    );
    bool_setter!(
        write_quit_after_save_copy_export,
        quitAfterSaveCopyExport,
        quitAfterSaveCopyExport_changed,
        gui,
        quit_after_save_copy_export
    );
    bool_setter!(
        write_capture_on_click,
        captureOnClick,
        captureOnClick_changed,
        gui,
        capture_on_click
    );
    bool_setter!(
        write_video_include_pointer,
        videoIncludePointer,
        videoIncludePointer_changed,
        gui,
        video_include_pointer
    );
    bool_setter!(
        write_video_record_system_audio,
        videoRecordSystemAudio,
        videoRecordSystemAudio_changed,
        gui,
        video_record_system_audio
    );
    bool_setter!(
        write_video_record_microphone,
        videoRecordMicrophone,
        videoRecordMicrophone_changed,
        gui,
        video_record_microphone
    );

    pub fn write_capture_delay(mut self: Pin<&mut Self>, value: f64) {
        let value = if value.is_finite() && value >= 0.0 {
            value
        } else {
            0.0
        };
        config::with_store(|store| {
            store.settings_mut().gui.capture_delay = value;
        });
        if *self.captureDelay() != value {
            self.as_mut().rust_mut().captureDelay = value;
            self.as_mut().captureDelay_changed();
        }
    }

    pub fn write_capture_mode(mut self: Pin<&mut Self>, value: i32) {
        let Some(mode) = config::capture_mode_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().gui.capture_mode = mode;
        });
        if *self.captureMode() != value {
            self.as_mut().rust_mut().captureMode = value;
            self.as_mut().captureMode_changed();
        }
    }

    pub fn write_show_magnifier(mut self: Pin<&mut Self>, value: i32) {
        let Some(mode) = config::show_magnifier_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().general.show_magnifier = mode;
        });
        if *self.showMagnifier() != value {
            self.as_mut().rust_mut().showMagnifier = value;
            self.as_mut().showMagnifier_changed();
        }
    }

    pub fn write_remember_selection_rect(mut self: Pin<&mut Self>, value: i32) {
        let Some(mode) = config::remember_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().general.remember_selection_rect = mode;
        });
        if *self.rememberSelectionRect() != value {
            self.as_mut().rust_mut().rememberSelectionRect = value;
            self.as_mut().rememberSelectionRect_changed();
        }
    }

    pub fn write_selection_rect(mut self: Pin<&mut Self>, value: &QRectF) {
        let rect = RectF::new(value.x(), value.y(), value.width(), value.height());
        config::with_store(|store| {
            store.settings_mut().gui.selection_rect = config::rect_to_config(rect);
        });
        if self.selectionRect() != value {
            self.as_mut().rust_mut().selectionRect = value.clone();
            self.as_mut().selectionRect_changed();
        }
    }

    pub fn write_image_filename_template(mut self: Pin<&mut Self>, value: &QString) {
        let mut template = String::from(value);
        let mut format_override: Option<&str> = None;
        let lower = template.to_lowercase();
        for (extension, format) in [
            (".png", "png"),
            (".jpg", "jpeg"),
            (".jpeg", "jpeg"),
            (".jpe", "jpeg"),
            (".jfif", "jpeg"),
            (".webp", "webp"),
            (".avif", "avif"),
            (".jxl", "jxl"),
        ] {
            if lower.ends_with(extension) && template.len() > extension.len() {
                template.truncate(template.len() - extension.len());
                format_override = Some(format);
                break;
            }
        }
        let effective_format = if let Some(format) = format_override {
            config::with_store(|store| {
                store.settings_mut().image_save.preferred_image_format = format.to_string();
            });
            if String::from(self.preferredImageFormat()) != format {
                self.as_mut().rust_mut().preferredImageFormat = QString::from(format);
                self.as_mut().preferredImageFormat_changed();
            }
            format.to_string()
        } else {
            String::from(self.preferredImageFormat())
        };
        config::with_store(|store| {
            store.settings_mut().image_save.image_filename_template = template.clone();
        });
        let now = now_ms();
        let preview = preview_for(&template, now);
        let image_preview =
            preview_with_extension(&template, &image_extension(&effective_format), now);
        if String::from(self.imageFilenameTemplate()) != template {
            self.as_mut().rust_mut().imageFilenameTemplate = QString::from(template.as_str());
            self.as_mut().imageFilenameTemplate_changed();
        }
        if String::from(self.filenamePreview()) != preview {
            self.as_mut().rust_mut().filenamePreview = QString::from(preview.as_str());
            self.as_mut().filenamePreview_changed();
        }
        if String::from(self.imageSavePreview()) != image_preview {
            self.as_mut().rust_mut().imageSavePreview = QString::from(image_preview.as_str());
            self.as_mut().imageSavePreview_changed();
        }
    }

    pub fn write_clipboard_group(mut self: Pin<&mut Self>, value: i32) {
        let Some(group) = config::clipboard_group_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().general.clipboard_group = group;
        });
        if *self.clipboardGroup() != value {
            self.as_mut().rust_mut().clipboardGroup = value;
            self.as_mut().clipboardGroup_changed();
        }
    }

    pub fn write_preferred_video_format(mut self: Pin<&mut Self>, value: i32) {
        let Some(format) = config::video_format_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().video_save.preferred_video_format = format;
        });
        if *self.preferredVideoFormat() != value {
            self.as_mut().rust_mut().preferredVideoFormat = value;
            self.as_mut().preferredVideoFormat_changed();
        }
        let preview = preview_with_extension(
            &String::from(self.videoFilenameTemplate()),
            video_extension(value),
            now_ms(),
        );
        if String::from(self.videoSavePreview()) != preview {
            self.as_mut().rust_mut().videoSavePreview = QString::from(preview.as_str());
            self.as_mut().videoSavePreview_changed();
        }
    }

    pub fn write_launch_action(mut self: Pin<&mut Self>, value: i32) {
        let Some(action) = config::launch_action_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().general.launch_action = action;
        });
        if *self.launchAction() != value {
            self.as_mut().rust_mut().launchAction = value;
            self.as_mut().launchAction_changed();
        }
    }

    pub fn write_print_key_running_action(mut self: Pin<&mut Self>, value: i32) {
        let Some(action) = config::print_key_from_i32(value) else {
            return;
        };
        config::with_store(|store| {
            store.settings_mut().general.print_key_running_action = action;
        });
        if *self.printKeyRunningAction() != value {
            self.as_mut().rust_mut().printKeyRunningAction = value;
            self.as_mut().printKeyRunningAction_changed();
        }
    }

    pub fn write_image_save_location(mut self: Pin<&mut Self>, value: &QString) {
        let location = String::from(value);
        config::with_store(|store| {
            store.settings_mut().image_save.image_save_location = location.clone();
        });
        if String::from(self.imageSaveLocation()) != location {
            self.as_mut().rust_mut().imageSaveLocation = value.clone();
            self.as_mut().imageSaveLocation_changed();
        }
    }

    pub fn write_image_compression_quality(mut self: Pin<&mut Self>, value: i32) {
        let value = value.clamp(0, 100);
        config::with_store(|store| {
            store.settings_mut().image_save.image_compression_quality = value as u32;
        });
        if *self.imageCompressionQuality() != value {
            self.as_mut().rust_mut().imageCompressionQuality = value;
            self.as_mut().imageCompressionQuality_changed();
        }
    }

    pub fn write_preferred_image_format(mut self: Pin<&mut Self>, value: &QString) {
        let requested = String::from(value);
        let format = ImageFormat::from_name(&requested)
            .map(|format| format.qt_format().to_string())
            .unwrap_or_else(|| "png".to_string());
        config::with_store(|store| {
            store.settings_mut().image_save.preferred_image_format = format.clone();
        });
        if String::from(self.preferredImageFormat()) != format {
            self.as_mut().rust_mut().preferredImageFormat = QString::from(format.as_str());
            self.as_mut().preferredImageFormat_changed();
        }
        let preview = preview_with_extension(
            &String::from(self.imageFilenameTemplate()),
            &image_extension(&format),
            now_ms(),
        );
        if String::from(self.imageSavePreview()) != preview {
            self.as_mut().rust_mut().imageSavePreview = QString::from(preview.as_str());
            self.as_mut().imageSavePreview_changed();
        }
    }

    pub fn write_video_save_location(mut self: Pin<&mut Self>, value: &QString) {
        let location = String::from(value);
        config::with_store(|store| {
            store.settings_mut().video_save.video_save_location = location.clone();
        });
        if String::from(self.videoSaveLocation()) != location {
            self.as_mut().rust_mut().videoSaveLocation = value.clone();
            self.as_mut().videoSaveLocation_changed();
        }
    }

    pub fn write_video_filename_template(mut self: Pin<&mut Self>, value: &QString) {
        let mut template = String::from(value);
        let mut format_override: Option<i32> = None;
        let lower = template.to_lowercase();
        for (extension, format) in [(".webm", 1), (".mp4", 2), (".webp", 4), (".gif", 8)] {
            if lower.ends_with(extension) && template.len() > extension.len() {
                template.truncate(template.len() - extension.len());
                format_override = Some(format);
                break;
            }
        }
        let effective_format = if let Some(format) = format_override {
            if let Some(parsed) = config::video_format_from_i32(format) {
                config::with_store(|store| {
                    store.settings_mut().video_save.preferred_video_format = parsed;
                });
            }
            if *self.preferredVideoFormat() != format {
                self.as_mut().rust_mut().preferredVideoFormat = format;
                self.as_mut().preferredVideoFormat_changed();
            }
            format
        } else {
            *self.preferredVideoFormat()
        };
        config::with_store(|store| {
            store.settings_mut().video_save.video_filename_template = template.clone();
        });
        if String::from(self.videoFilenameTemplate()) != template {
            self.as_mut().rust_mut().videoFilenameTemplate = QString::from(template.as_str());
            self.as_mut().videoFilenameTemplate_changed();
        }
        let preview =
            preview_with_extension(&template, video_extension(effective_format), now_ms());
        if String::from(self.videoSavePreview()) != preview {
            self.as_mut().rust_mut().videoSavePreview = QString::from(preview.as_str());
            self.as_mut().videoSavePreview_changed();
        }
    }

    pub fn image_format_supported_qml(&self, format: &QString) -> bool {
        qobject::image_format_supported(format)
    }

    pub fn image_format_supports_quality_qml(&self, format: &QString) -> bool {
        qobject::image_format_supports_quality(format)
    }

    pub fn image_format_extension(&self, format: &QString) -> QString {
        QString::from(image_extension(&String::from(format)).as_str())
    }

    pub fn video_format_extension(&self, format: i32) -> QString {
        QString::from(video_extension(format))
    }

    pub fn filename_placeholders(&self, show_extras: bool) -> QStringList {
        let mut rows: Vec<QString> = FILENAME_PLACEHOLDERS
            .iter()
            .filter(|placeholder| {
                !placeholder.flags.is_hidden() && (show_extras || !placeholder.flags.is_extra())
            })
            .map(|placeholder| {
                QString::from(
                    format!("{}\t{}", placeholder.token, placeholder.description_en).as_str(),
                )
            })
            .collect();
        rows.push(QString::from("/\tTo save to a sub-folder"));
        rows.iter().collect()
    }

    pub fn default_image_save_location(&self) -> QString {
        let defaults = ConfigSettings::defaults(&DefaultLocations::from_env());
        QString::from(defaults.image_save.image_save_location.as_str())
    }

    pub fn default_video_save_location(&self) -> QString {
        let defaults = ConfigSettings::defaults(&DefaultLocations::from_env());
        QString::from(defaults.video_save.video_save_location.as_str())
    }

    pub fn is_wayland_session(&self) -> bool {
        std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
            || std::env::var_os("WAYLAND_DISPLAY").is_some()
    }

    pub fn write_close_after_ocr(mut self: Pin<&mut Self>, value: bool) {
        config::with_store(|store| {
            store.settings_mut().general.close_after_ocr = value;
        });
        if *self.closeAfterOcr() != value {
            self.as_mut().rust_mut().closeAfterOcr = value;
            self.as_mut().closeAfterOcr_changed();
        }
    }

    pub fn write_ocr_languages(mut self: Pin<&mut Self>, value: &QStringList) {
        let languages = qstringlist_to_strings(value);
        config::with_store(|store| {
            store.settings_mut().general.ocr_languages = languages;
        });
        if self.ocrLanguages() != value {
            self.as_mut().rust_mut().ocrLanguages = value.clone();
            self.as_mut().ocrLanguages_changed();
        }
    }

    pub fn save_now(&self) -> bool {
        config::save().is_ok()
    }

    pub fn preview_for_at(&self, template_string: &QString, msecs_since_epoch: i64) -> QString {
        let template = String::from(template_string);
        QString::from(preview_for(&template, msecs_since_epoch).as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_formats_date_tokens_with_qlocale() {
        let preview = preview_for(
            "Foto_<yyyy>_<MM>_<dd>_<HH><mm><ss>_<title>",
            PREVIEW_GOLDEN_MS,
        );
        assert!(preview.contains("2019"), "{preview}");
        assert!(preview.contains("22"), "{preview}");
        assert!(preview.ends_with("_Spectacle"), "{preview}");
        assert!(preview.contains("204325"), "{preview}");
    }

    #[test]
    fn preview_rejects_out_of_range_timestamp() {
        assert_eq!(preview_for("Foto_<yyyy>", i64::MAX), "");
    }
}
