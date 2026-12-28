//! QML singleton `ExportManager` (F4): ponte CXX-Qt sobre `spectacle-export`
//! com Save/SaveAs/CopyImage/CopyPath, diálogo `QFileDialog`, clipboard via
//! `export_shim.cpp` e encode por `QImageWriter` (Quality/Compression e
//! `scaledImageFromSubGeometry`).
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::OnceLock;

use chrono::{TimeZone, Utc};
use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QByteArray, QString, QStringList, QVariant};
use regex::Regex;
use spectacle_config::Settings;
use spectacle_config::settings::{file_url_to_path, path_to_file_url};
use spectacle_domain::ExportAction;
use spectacle_domain::filename_engine::format_filename;
use spectacle_export::{
    ExportError, ExportSession, TempWorkspace, auto_increment_filename, autosave_filename,
    can_share_encoded_data, ensure_location_exists, image_file_suffix, should_copy_path,
    write_local_file_atomic, write_temp_file, writer_compression,
};

use crate::config;
use crate::settings::QtLocaleDateFormatter;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/export_shim.h");
        #[cxx_name = "spectacle_qt_export_load_image"]
        fn load_image(path: &QString) -> QVariant;
        #[cxx_name = "spectacle_qt_export_image_is_null"]
        fn image_is_null(image: &QVariant) -> bool;
        #[cxx_name = "spectacle_qt_export_image_width"]
        fn image_width(image: &QVariant) -> i32;
        #[cxx_name = "spectacle_qt_export_image_height"]
        fn image_height(image: &QVariant) -> i32;
        #[cxx_name = "spectacle_qt_export_image_dpr"]
        fn image_dpr(image: &QVariant) -> f64;
        #[cxx_name = "spectacle_qt_export_image_window_title"]
        fn image_window_title(image: &QVariant) -> QString;
        #[cxx_name = "spectacle_qt_export_encode_image"]
        fn encode_image(
            image: &QVariant,
            suffix: &QString,
            quality: i32,
            compression: i32,
        ) -> QByteArray;
        #[cxx_name = "spectacle_qt_export_last_error"]
        fn last_writer_error() -> QString;
        #[cxx_name = "spectacle_qt_export_clipboard_has_same_image"]
        fn clipboard_has_same_image(image: &QVariant) -> bool;
        #[cxx_name = "spectacle_qt_export_clipboard_set_image"]
        fn clipboard_set_image(
            image: &QVariant,
            encoded: &QByteArray,
            mime_type: &QString,
            suggested_name: &QString,
        );
        #[cxx_name = "spectacle_qt_export_clipboard_set_text"]
        fn clipboard_set_text(text: &QString);
        #[cxx_name = "spectacle_qt_export_open_save_dialog"]
        fn open_save_dialog(
            owner: usize,
            directory: &QString,
            filename: &QString,
            preferred_extension: &QString,
        );
        #[cxx_name = "spectacle_qt_export_open_video_save_dialog"]
        fn open_video_save_dialog(
            owner: usize,
            directory: &QString,
            filename: &QString,
            preferred_extension: &QString,
        );
        #[cxx_name = "spectacle_qt_export_remote_save"]
        fn remote_save(encoded: &QByteArray, url: &QString, default_dir_url: &QString) -> QString;
        #[cxx_name = "spectacle_qt_export_add_recent_document"]
        fn add_recent_document(url: &QString);
        #[cxx_name = "spectacle_qt_export_notify_screenshot"]
        fn notify_screenshot(
            actions: i32,
            save_url: &QString,
            mode_label: &QString,
            default_image_save_url: &QString,
        );
        #[cxx_name = "spectacle_qt_export_notify_recording"]
        fn notify_recording(
            actions: i32,
            save_url: &QString,
            mode_label: &QString,
            default_video_save_url: &QString,
        );
        #[cxx_name = "spectacle_qt_export_open_screenshots_folder"]
        fn open_screenshots_folder(url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_hold_event_loop"]
        fn hold_event_loop();
        #[cxx_name = "spectacle_qt_export_release_event_loop"]
        fn release_event_loop();
        #[cxx_name = "spectacle_qt_export_schedule_call"]
        fn schedule_call(owner: usize, delay_ms: i32, method: &QString);
        #[cxx_name = "spectacle_qt_export_close_all_windows"]
        fn close_all_windows();
        #[cxx_name = "spectacle_qt_export_print_preview"]
        fn print_preview(image: &QVariant, width: i32, height: i32) -> QVariant;
        #[cxx_name = "spectacle_qt_export_print_to_pdf"]
        fn print_to_pdf(image: &QVariant, path: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_open_print_dialog"]
        fn open_print_dialog(owner: usize, image: &QVariant) -> bool;
        #[cxx_name = "spectacle_qt_export_image_application_names"]
        fn image_application_names() -> QStringList;
        #[cxx_name = "spectacle_qt_export_open_with_application"]
        fn open_with_application(index: i32, url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_open_with_dialog"]
        fn open_with_dialog(url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_show_purpose_menu"]
        fn show_purpose_menu(owner: usize, url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_scan_qr_async"]
        fn scan_qr_async(image: &QVariant, owner: usize);
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/core_factory.h");
        #[cxx_name = "spectacle_qt_inline_message_push"]
        fn inline_message_push(
            text: &QString,
            data: &QVariant,
            message_type: i32,
            subtype: i32,
            controls: i32,
            behaviors: i32,
        );
        #[cxx_name = "spectacle_qt_register_export_manager"]
        fn register_export_manager(manager: usize);
        #[cxx_name = "spectacle_qt_core_show_error_message"]
        fn report_export_error(message: &QString, start_mode: i32);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, hasImage, READ, NOTIFY)]
        #[qproperty(i32, imageWidth, READ, NOTIFY)]
        #[qproperty(i32, imageHeight, READ, NOTIFY)]
        #[qproperty(f64, imageDevicePixelRatio, READ, NOTIFY)]
        #[qproperty(bool, imageSavedNotInTemp, READ, NOTIFY)]
        #[qproperty(QString, lastError, READ, NOTIFY)]
        #[qproperty(QString, lastExportedUrl, READ, NOTIFY)]
        #[qproperty(i32, lastExportedActions, READ, NOTIFY)]
        #[qproperty(i32, exportCount, READ, NOTIFY)]
        #[qproperty(QString, tempFile, READ, NOTIFY)]
        #[qproperty(i32, startMode, READ, WRITE, NOTIFY)]
        #[qproperty(bool, noNotify, READ, WRITE, NOTIFY)]
        #[qproperty(QString, captureModeLabel, READ, WRITE, NOTIFY)]
        #[qproperty(i32, allDoneCount, READ, NOTIFY)]
        #[qproperty(i32, pendingNotifications, READ, NOTIFY)]
        #[qproperty(i32, notificationTimeoutMs, READ, WRITE, NOTIFY)]
        type ExportManager = super::ExportManagerRust;

        #[qsignal]
        #[cxx_name = "imageExported"]
        fn image_exported(self: Pin<&mut ExportManager>, actions: i32, url: QString);

        #[qsignal]
        #[cxx_name = "videoExported"]
        fn video_exported(self: Pin<&mut ExportManager>, actions: i32, url: QString);

        #[qsignal]
        #[cxx_name = "allDone"]
        fn all_done(self: Pin<&mut ExportManager>);

        #[qinvokable]
        #[cxx_name = "setImageFromFile"]
        fn set_image_from_file(self: Pin<&mut Self>, path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "setImage"]
        fn set_image(self: Pin<&mut Self>, image: &QVariant);

        #[qinvokable]
        #[cxx_name = "currentImage"]
        fn current_image(&self) -> QVariant;

        #[qinvokable]
        #[cxx_name = "clearImage"]
        fn clear_image(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "updateTimestamp"]
        fn update_timestamp(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "setTimestamp"]
        fn set_timestamp(self: Pin<&mut Self>, msecs_since_epoch: i64);

        #[qinvokable]
        #[cxx_name = "getAutosaveFilename"]
        fn get_autosave_filename(self: Pin<&mut Self>) -> QString;

        #[qinvokable]
        #[cxx_name = "tempSave"]
        fn temp_save(self: Pin<&mut Self>) -> QString;

        #[qinvokable]
        #[cxx_name = "exportImage"]
        fn export_image(self: Pin<&mut Self>, actions: i32, url: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "saveAsFinished"]
        fn save_as_finished(self: Pin<&mut Self>, accepted: bool, url: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "tempVideoUrl"]
        fn temp_video_url(self: Pin<&mut Self>, filename: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "exportVideo"]
        fn export_video(
            self: Pin<&mut Self>,
            actions: i32,
            input_url: &QString,
            output_url: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "exportRecordedVideo"]
        fn export_recorded_video(
            self: Pin<&mut Self>,
            input_url: &QString,
            mode_label: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "videoSaveAsFinished"]
        fn video_save_as_finished(self: Pin<&mut Self>, accepted: bool, url: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "openDefaultScreenshotsFolder"]
        fn open_default_screenshots_folder(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "notificationExpired"]
        fn notification_expired(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "allDoneTimeout"]
        fn all_done_timeout(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "notificationLifecycleDone"]
        fn notification_lifecycle_done(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "printImage"]
        fn print_image(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "printFinished"]
        fn print_finished(self: Pin<&mut Self>, success: bool);

        #[qinvokable]
        #[cxx_name = "imageApplications"]
        fn image_applications(&self) -> QStringList;

        #[qinvokable]
        #[cxx_name = "openInApplication"]
        fn open_in_application(self: Pin<&mut Self>, index: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "openWithDialog"]
        fn open_with_dialog(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "shareImage"]
        fn share_image(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "shareFinished"]
        fn share_finished(self: Pin<&mut Self>, error: i32, message: &QString);

        #[qinvokable]
        #[cxx_name = "dragImage"]
        fn drag_image(self: Pin<&mut Self>) -> QVariant;

        #[qinvokable]
        #[cxx_name = "scanQRCode"]
        fn scan_qr_code(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "qrCodeScanned"]
        fn qr_code_scanned(self: Pin<&mut Self>, content: &QVariant);

        #[qinvokable]
        #[cxx_name = "autoExportActions"]
        fn auto_export_actions(
            self: Pin<&mut Self>,
            copy_image: bool,
            copy_path: bool,
            output: bool,
            video_mode: bool,
        ) -> i32;

        #[qinvokable]
        #[cxx_name = "notifyRecordingSaved"]
        fn notify_recording_saved(
            &self,
            actions: i32,
            save_url: &QString,
            recording_mode: i32,
            default_video_save_url: &QString,
        ) -> bool;
    }

    impl cxx_qt::Initialize for ExportManager {}
}

struct PendingSaveAs {
    actions: ExportAction,
    original_url: String,
}

struct PendingVideoSaveAs {
    actions: i32,
    input_url: String,
    output_url: String,
}

#[allow(non_snake_case)]
pub struct ExportManagerRust {
    session: ExportSession,
    image: QVariant,
    hasImage: bool,
    imageWidth: i32,
    imageHeight: i32,
    imageDevicePixelRatio: f64,
    imageSavedNotInTemp: bool,
    lastError: QString,
    lastExportedUrl: QString,
    lastExportedActions: i32,
    exportCount: i32,
    tempFile: QString,
    startMode: i32,
    noNotify: bool,
    captureModeLabel: QString,
    allDoneCount: i32,
    pendingNotifications: i32,
    notificationTimeoutMs: i32,
    workspace: Option<TempWorkspace>,
    pendingSaveAs: Option<PendingSaveAs>,
    pendingVideoSaveAs: Option<PendingVideoSaveAs>,
}

impl Default for ExportManagerRust {
    fn default() -> Self {
        Self {
            session: ExportSession::new(),
            image: QVariant::default(),
            hasImage: false,
            imageWidth: 0,
            imageHeight: 0,
            imageDevicePixelRatio: 1.0,
            imageSavedNotInTemp: false,
            lastError: QString::from(""),
            lastExportedUrl: QString::from(""),
            lastExportedActions: 0,
            exportCount: 0,
            tempFile: QString::from(""),
            startMode: 0, // Gui
            noNotify: false,
            captureModeLabel: QString::from("All Screens"),
            allDoneCount: 0,
            pendingNotifications: 0,
            notificationTimeoutMs: 10000,
            workspace: None,
            pendingSaveAs: None,
            pendingVideoSaveAs: None,
        }
    }
}

fn path_from_url(url: &str) -> PathBuf {
    if url.starts_with("file://") {
        file_url_to_path(url)
    } else {
        PathBuf::from(url)
    }
}

fn is_remote_url(url: &str) -> bool {
    url.contains("://") && !url.starts_with("file://")
}

/// Equivalente a `QUrl::adjusted(QUrl::RemoveFilename)`: se a URL termina em
/// `/` ela própria é o diretório; senão remove o último componente.
fn url_directory(url: &str) -> Option<PathBuf> {
    if url.is_empty() {
        return None;
    }
    let path = path_from_url(url);
    if url.ends_with('/') {
        Some(path)
    } else {
        path.parent().map(Path::to_path_buf)
    }
}

fn normalize_url(url: &str) -> String {
    if url.is_empty() {
        String::new()
    } else if url.contains("://") {
        url.to_string()
    } else {
        path_to_file_url(Path::new(url))
    }
}

fn url_file_name(url: &str) -> Option<String> {
    if is_remote_url(url) {
        let trimmed = url
            .split(['?', '#'])
            .next()
            .unwrap_or(url)
            .trim_end_matches('/');
        let name = trimmed.rsplit('/').next().unwrap_or("");
        (!name.is_empty()).then(|| name.to_string())
    } else {
        path_from_url(url)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }
}

fn suffix_for_url(url: &str, preferred_format: &str) -> String {
    if is_remote_url(url) {
        let trimmed = url.split(['?', '#']).next().unwrap_or(url);
        image_file_suffix(
            Path::new(trimmed.rsplit('/').next().unwrap_or(trimmed)),
            preferred_format,
        )
    } else {
        image_file_suffix(&path_from_url(url), preferred_format)
    }
}

const IM_TYPE_INFORMATION: i32 = 0;
const IM_TYPE_POSITIVE: i32 = 1;
const IM_TYPE_ERROR: i32 = 2;
const IM_SUBTYPE_COPY: i32 = 1;
const IM_SUBTYPE_SAVE: i32 = 2;
const IM_SUBTYPE_SHARE: i32 = 3;
const IM_SUBTYPE_SCAN: i32 = 4;
const IM_CONTROL_OPEN_FOLDER: i32 = 1;
const IM_CONTROL_COPY: i32 = 2;
const IM_CONTROL_BUSY: i32 = 4;
const IM_BEHAVIOR_TIMEOUT: i32 = 1;
const IM_BEHAVIOR_DELAY: i32 = 2;

fn is_temp_video_path(path: &Path) -> bool {
    path.components().any(|component| {
        let name = component.as_os_str().to_string_lossy();
        name.starts_with("Spectacle.") && name.len() == "Spectacle.".len() + 6
    })
}

fn list_dir_files(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(path)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    entry
                        .file_type()
                        .map(|kind| kind.is_file())
                        .unwrap_or(false)
                })
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

impl ExportManagerRust {
    fn set_error(&mut self, message: &str) {
        let translated = crate::i18n::tr_any(message);
        self.lastError = QString::from(translated.as_str());
        let message_q = QString::from(translated.as_str());
        qobject::report_export_error(&message_q, self.startMode);
    }

    fn reset_error(&mut self) {
        self.lastError = QString::from("");
    }

    fn push_inline_variant(
        &self,
        text: &str,
        data: &QVariant,
        message_type: i32,
        subtype: i32,
        controls: i32,
        behaviors: i32,
    ) {
        let translated = crate::i18n::tr_any(text);
        let text_q = QString::from(translated.as_str());
        qobject::inline_message_push(&text_q, data, message_type, subtype, controls, behaviors);
    }

    fn push_inline(
        &self,
        text: &str,
        data_url: Option<&str>,
        message_type: i32,
        subtype: i32,
        controls: i32,
        behaviors: i32,
    ) {
        let data = match data_url {
            Some(url) => {
                let url_q = QString::from(url);
                QVariant::from(&url_q)
            }
            None => QVariant::default(),
        };
        self.push_inline_variant(text, &data, message_type, subtype, controls, behaviors);
    }

    fn fail_with(&mut self, message: &str, subtype: i32) -> bool {
        self.set_error(message);
        if self.startMode == 0 {
            let text = String::from(&self.lastError);
            self.push_inline(&text, None, IM_TYPE_ERROR, subtype, 0, 0);
        }
        false
    }

    fn push_progress(&self, save_requested: bool, copy_image: bool) {
        if save_requested {
            self.push_inline(
                &crate::i18n::tr("@info", "Saving image…"),
                None,
                IM_TYPE_INFORMATION,
                IM_SUBTYPE_SAVE,
                IM_CONTROL_BUSY,
                IM_BEHAVIOR_DELAY,
            );
        } else if copy_image {
            self.push_inline(
                &crate::i18n::tr("@info", "Copying image to the clipboard…"),
                None,
                IM_TYPE_INFORMATION,
                IM_SUBTYPE_COPY,
                IM_CONTROL_BUSY,
                IM_BEHAVIOR_DELAY,
            );
        }
    }

    fn push_success_message(
        &self,
        actions: ExportAction,
        saved_ok: bool,
        copy_path_wanted: bool,
        exported_url: &str,
    ) {
        if saved_ok {
            let file_name = url_file_name(exported_url).unwrap_or_default();
            let text = if actions.contains(ExportAction::COPY_IMAGE) {
                crate::i18n::tr(
                    "@info",
                    "The screenshot was copied to the clipboard and saved as <link url=\"%1\">%2</link>",
                )
                .replace("%1", exported_url)
                .replace("%2", &file_name)
            } else if copy_path_wanted {
                crate::i18n::tr(
                    "@info",
                    "The screenshot has been saved as <link url=\"%1\">%2</link> and its location has been copied to clipboard",
                )
                .replace("%1", exported_url)
                .replace("%2", &file_name)
            } else {
                crate::i18n::tr(
                    "@info",
                    "The screenshot was saved as <link url=\"%1\">%2</link>",
                )
                .replace("%1", exported_url)
                .replace("%2", &file_name)
            };
            self.push_inline(
                &text,
                Some(exported_url),
                IM_TYPE_POSITIVE,
                IM_SUBTYPE_SAVE,
                IM_CONTROL_OPEN_FOLDER,
                0,
            );
        } else if actions.contains(ExportAction::COPY_IMAGE) {
            self.push_inline(
                &crate::i18n::tr("@info", "The screenshot has been copied to the clipboard."),
                None,
                IM_TYPE_POSITIVE,
                IM_SUBTYPE_COPY,
                0,
                IM_BEHAVIOR_TIMEOUT,
            );
        }
    }

    fn encode(&self, suffix: &str, quality: i32, compression: i32) -> Option<Vec<u8>> {
        let bytes =
            qobject::encode_image(&self.image, &QString::from(suffix), quality, compression);
        let vec: Vec<u8> = Vec::from(&bytes);
        if vec.is_empty() { None } else { Some(vec) }
    }

    fn writer_error_or(&self, fallback: &str) -> String {
        let error = String::from(qobject::last_writer_error());
        if error.is_empty() {
            fallback.to_string()
        } else {
            error
        }
    }

    fn autosave_path(&self, settings: &Settings) -> Result<PathBuf, ExportError> {
        let save_url = settings.image_save.image_save_location.as_str();
        let base_dir =
            ensure_location_exists(save_url).map_err(|_| ExportError::CreateDirectory {
                path: file_url_to_path(save_url),
            })?;
        let title = String::from(qobject::image_window_title(&self.image));
        let title_opt = if title.is_empty() {
            None
        } else {
            Some(title.as_str())
        };
        let mut list_files = |path: &Path| list_dir_files(path);
        let mut exists = |path: &Path| path.exists();
        Ok(autosave_filename(
            &base_dir,
            &settings.image_save.image_filename_template,
            self.session.timestamp(),
            title_opt,
            &settings.image_save.preferred_image_format,
            &QtLocaleDateFormatter,
            &mut list_files,
            &mut exists,
        ))
    }

    fn open_url_for_launch(&mut self, owner: usize) -> Option<String> {
        let settings = config::load_settings();
        if self.session.image_saved_not_in_temp()
            && !settings.image_save.last_image_save_location.is_empty()
        {
            return Some(settings.image_save.last_image_save_location.clone());
        }
        let path = self.autosave_path(&settings).ok()?;
        let url = path_to_file_url(&path);
        if self.export_image_impl(owner, ExportAction::SAVE, &url) {
            Some(url)
        } else {
            let exported = String::from(&self.lastExportedUrl);
            if exported.is_empty() {
                None
            } else {
                Some(exported)
            }
        }
    }

    fn open_in_application_impl(&mut self, owner: usize, index: i32) -> bool {
        match self.open_url_for_launch(owner) {
            Some(url) => qobject::open_with_application(index, &QString::from(url.as_str())),
            None => false,
        }
    }

    fn open_with_dialog_impl(&mut self, owner: usize) -> bool {
        match self.open_url_for_launch(owner) {
            Some(url) => qobject::open_with_dialog(&QString::from(url.as_str())),
            None => false,
        }
    }

    fn temp_save_impl(&mut self) -> Result<PathBuf, ExportError> {
        if let Some(path) = self.session.reusable_temp_file() {
            self.tempFile = QString::from(path.to_string_lossy().as_ref());
            return Ok(path);
        }
        if self.workspace.is_none() {
            let workspace = TempWorkspace::create_in(&std::env::temp_dir())
                .map_err(|_| ExportError::TempFile)?;
            self.workspace = Some(workspace);
        }
        let settings = config::load_settings();
        let preferred = settings
            .image_save
            .preferred_image_format
            .to_ascii_lowercase();
        let title = String::from(qobject::image_window_title(&self.image));
        let title_opt = if title.is_empty() {
            None
        } else {
            Some(title.as_str())
        };
        let mut list_files = |path: &Path| list_dir_files(path);
        let path = {
            let workspace = self.workspace.as_ref().expect("workspace criado");
            self.session.new_temp_path(
                workspace,
                &settings,
                title_opt,
                &QtLocaleDateFormatter,
                &mut list_files,
            )
        };
        let suffix = image_file_suffix(&path, &preferred);
        let quality = settings.image_save.image_compression_quality.min(100) as i32;
        let compression = writer_compression(&suffix).unwrap_or(-1);
        let bytes = match self.encode(&suffix, quality, compression) {
            Some(bytes) => bytes,
            None => {
                let message = self.writer_error_or(
                    "Cannot save screenshot. Error while writing temporary local file.",
                );
                self.set_error(&message);
                return Err(ExportError::TempFile);
            }
        };
        if let Err(error) = write_temp_file(&path, &bytes) {
            self.set_error(&error.to_string());
            return Err(ExportError::TempFile);
        }
        self.session.set_temp_file(Some(path.clone()));
        self.tempFile = QString::from(path.to_string_lossy().as_ref());
        Ok(path)
    }

    fn begin_save_as(&mut self, owner: usize, actions: ExportAction, url: &str) {
        let settings = config::load_settings();
        let preferred = settings
            .image_save
            .preferred_image_format
            .to_ascii_lowercase();
        let explicit_path = if url.is_empty() {
            None
        } else {
            Some(path_from_url(url))
        };
        let default_dir = ensure_location_exists(&settings.image_save.image_save_location)
            .unwrap_or_else(|_| file_url_to_path(&settings.image_save.image_save_location));
        let mut directory = default_dir.clone();
        if explicit_path.is_some() {
            if let Some(dir) = url_directory(url)
                && dir.exists()
            {
                directory = dir;
            }
        } else if !settings.image_save.last_image_save_as_location.is_empty()
            && let Some(dir) = url_directory(&settings.image_save.last_image_save_as_location)
            && dir.exists()
        {
            directory = dir;
        }
        let filename = explicit_path
            .as_ref()
            .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                let title = String::from(qobject::image_window_title(&self.image));
                let title_opt = if title.is_empty() {
                    None
                } else {
                    Some(title.as_str())
                };
                let mut list_files = |path: &Path| list_dir_files(path);
                let formatted = format_filename(
                    &settings.image_save.image_filename_template,
                    self.session.timestamp(),
                    title_opt,
                    Some(&directory),
                    &QtLocaleDateFormatter,
                    &mut list_files,
                );
                format!("{formatted}.{preferred}")
            });
        self.pendingSaveAs = Some(PendingSaveAs {
            actions,
            original_url: url.to_string(),
        });
        qobject::open_save_dialog(
            owner,
            &QString::from(directory.to_string_lossy().as_ref()),
            &QString::from(filename.as_str()),
            &QString::from(preferred.as_str()),
        );
    }

    fn temp_video_url_impl(
        &mut self,
        filename: &str,
        settings: &Settings,
    ) -> Result<PathBuf, ExportError> {
        if self.workspace.is_none() {
            let workspace = TempWorkspace::create_in(&std::env::temp_dir())
                .map_err(|_| ExportError::TempFile)?;
            self.workspace = Some(workspace);
        }
        let workspace_path = self
            .workspace
            .as_ref()
            .expect("workspace criado")
            .path()
            .to_path_buf();
        let base_dir = ensure_location_exists(&settings.video_save.video_save_location)
            .unwrap_or_else(|_| file_url_to_path(&settings.video_save.video_save_location));
        let extension = settings.video_save.preferred_video_format.extension();
        let base_candidate = base_dir.join(filename);
        let base_string = base_candidate.to_string_lossy().into_owned();
        let mut exists = |candidate: &str| -> bool {
            let path = Path::new(candidate);
            if path.exists() {
                return true;
            }
            let relative = path.strip_prefix(&base_dir).unwrap_or(path);
            workspace_path.join(relative).exists()
        };
        let final_base = auto_increment_filename(&base_string, extension, &mut exists);
        let base_path = PathBuf::from(final_base);
        let relative = base_path
            .strip_prefix(&base_dir)
            .unwrap_or(base_path.as_path())
            .to_path_buf();
        let temp_path = workspace_path.join(relative);
        if let Some(parent) = temp_path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| ExportError::CreateDirectory {
                path: parent.to_path_buf(),
            })?;
        }
        Ok(temp_path)
    }

    fn begin_video_save_as(
        &mut self,
        owner: usize,
        actions: i32,
        input_url: &str,
        output_url: &str,
    ) {
        let settings = config::load_settings();
        let input_name = url_file_name(input_url).unwrap_or_default();
        let output_name = url_file_name(output_url).unwrap_or_default();
        let extension = Path::new(&input_name)
            .extension()
            .map(|ext| ext.to_string_lossy().into_owned())
            .filter(|ext| !ext.is_empty())
            .unwrap_or_else(|| {
                settings
                    .video_save
                    .preferred_video_format
                    .extension()
                    .to_string()
            });
        let default_dir = ensure_location_exists(&settings.video_save.video_save_location)
            .unwrap_or_else(|_| file_url_to_path(&settings.video_save.video_save_location));
        let mut directory = default_dir;
        if let Some(dir) = url_directory(output_url)
            && dir.exists()
        {
            directory = dir;
        } else if let Some(dir) = url_directory(&settings.video_save.last_video_save_as_location)
            && dir.exists()
        {
            directory = dir;
        }
        let filename = if !output_name.is_empty() {
            output_name
        } else if !input_name.is_empty() {
            input_name
        } else {
            format!("Screencast.{}", extension)
        };
        self.pendingVideoSaveAs = Some(PendingVideoSaveAs {
            actions,
            input_url: input_url.to_string(),
            output_url: output_url.to_string(),
        });
        qobject::open_video_save_dialog(
            owner,
            &QString::from(directory.to_string_lossy().as_ref()),
            &QString::from(filename.as_str()),
            &QString::from(extension.as_str()),
        );
    }

    fn export_video_impl(
        &mut self,
        owner: usize,
        actions: i32,
        input_url: &str,
        output_url: &str,
        recording_label: Option<&str>,
    ) -> bool {
        let action = ExportAction::from_bits(actions as u8);
        let any_save = action.intersects(ExportAction::ANY_SAVE);
        let input_name = url_file_name(input_url).unwrap_or_default();
        let input_path = path_from_url(input_url);
        if (input_name.is_empty() || !input_path.is_file()) && any_save {
            return self.fail_with(&ExportError::VideoInputMissing.to_string(), IM_SUBTYPE_SAVE);
        }
        let output_name = url_file_name(output_url).unwrap_or_default();
        if !output_url.is_empty() && output_name.is_empty() && any_save {
            return self.fail_with(
                &ExportError::VideoOutputInvalid.to_string(),
                IM_SUBTYPE_SAVE,
            );
        }
        if action.contains(ExportAction::SAVE_AS) {
            self.begin_video_save_as(owner, actions, input_url, output_url);
            return true;
        }

        let settings = config::load_settings();
        let input_normalized = normalize_url(input_url);
        let input_from_temp = is_temp_video_path(&input_path);
        let mut final_output = output_url.to_string();
        if final_output.is_empty() {
            if any_save && input_from_temp {
                let file_name = input_path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Screencast.webm".to_string());
                let base_dir = file_url_to_path(
                    settings
                        .video_save
                        .video_save_location
                        .trim_end_matches('/'),
                );
                final_output = path_to_file_url(&base_dir.join(file_name));
            } else {
                final_output = input_url.to_string();
            }
        }
        let output_normalized = normalize_url(&final_output);
        let mut saved = any_save && input_normalized == output_normalized;
        if any_save && !saved {
            let out_path = path_from_url(&final_output);
            let failure = || {
                ExportError::VideoSaveFailed {
                    path: final_output.clone(),
                }
                .to_string()
            };
            if is_remote_url(&final_output)
                || url_file_name(&final_output).unwrap_or_default().is_empty()
            {
                return self.fail_with(&failure(), IM_SUBTYPE_SAVE);
            }
            if let Some(parent) = out_path.parent()
                && !parent.as_os_str().is_empty()
                && std::fs::create_dir_all(parent).is_err()
            {
                return self.fail_with(&failure(), IM_SUBTYPE_SAVE);
            }
            let write_result = if input_from_temp {
                match std::fs::rename(&input_path, &out_path) {
                    Ok(()) => Ok(()),
                    Err(_) => std::fs::copy(&input_path, &out_path)
                        .and_then(|_| std::fs::remove_file(&input_path)),
                }
            } else {
                std::fs::copy(&input_path, &out_path).map(|_| ())
            };
            if write_result.is_err() {
                return self.fail_with(&failure(), IM_SUBTYPE_SAVE);
            }
            saved = true;
        }

        let copy_path_wanted = action.contains(ExportAction::COPY_PATH)
            || (saved
                && settings.general.clipboard_group
                    == spectacle_config::ClipboardGroup::PostScreenshotCopyLocation);
        if copy_path_wanted {
            let text = if is_remote_url(&final_output) {
                final_output.clone()
            } else {
                path_from_url(&final_output).to_string_lossy().into_owned()
            };
            qobject::clipboard_set_text(&QString::from(text.as_str()));
        }

        if saved || copy_path_wanted {
            self.reset_error();
            let mut exported_url = output_normalized.clone();
            if exported_url.is_empty() {
                exported_url = input_normalized.clone();
            }
            if saved {
                let normalized = if exported_url.starts_with("file://") {
                    exported_url.clone()
                } else {
                    path_to_file_url(Path::new(&exported_url))
                };
                config::with_store(|store| {
                    store.settings_mut().video_save.last_video_save_location = normalized.clone();
                });
                let _ = config::save();
                qobject::add_recent_document(&QString::from(normalized.as_str()));
                exported_url = normalized;
            }
            if saved {
                let file_name = url_file_name(&exported_url).unwrap_or_default();
                let file_name_q = QString::from(file_name.as_str());
                crate::core::qobject::set_viewer_title(3, &file_name_q); // Saved
            }
            self.lastExportedUrl = QString::from(exported_url.as_str());
            self.lastExportedActions = actions;
            self.exportCount += 1;
            if action.contains(ExportAction::USER_ACTION)
                && settings.gui.quit_after_save_copy_export
            {
                qobject::close_all_windows();
            }
            if self.startMode == 0 {
                if saved {
                    let file_name = url_file_name(&exported_url).unwrap_or_default();
                    let text = if copy_path_wanted && action.contains(ExportAction::COPY_PATH) {
                        format!(
                            "The video has been saved as <link url=\"{exported_url}\">{file_name}</link> and its location has been copied to clipboard"
                        )
                    } else {
                        format!(
                            "The video was saved as <link url=\"{exported_url}\">{file_name}</link>"
                        )
                    };
                    self.push_inline(
                        &text,
                        Some(&exported_url),
                        IM_TYPE_POSITIVE,
                        IM_SUBTYPE_SAVE,
                        IM_CONTROL_OPEN_FOLDER,
                        0,
                    );
                } else {
                    self.push_inline(
                        "The video location has been copied to the clipboard.",
                        None,
                        IM_TYPE_POSITIVE,
                        IM_SUBTYPE_COPY,
                        0,
                        IM_BEHAVIOR_TIMEOUT,
                    );
                }
            } else if !self.noNotify {
                let label = match recording_label {
                    Some(label) => QString::from(label),
                    None => self.captureModeLabel.clone(),
                };
                let default_dir = settings.video_save.video_save_location.clone();
                qobject::notify_recording(
                    actions,
                    &QString::from(exported_url.as_str()),
                    &label,
                    &QString::from(default_dir.as_str()),
                );
                self.pendingNotifications += 1;
                qobject::hold_event_loop();
                let timeout = self.notificationTimeoutMs.max(0);
                qobject::schedule_call(owner, timeout, &QString::from("notificationExpired"));
            } else {
                self.allDoneCount += 1;
            }
            true
        } else {
            false
        }
    }

    fn export_image_impl(&mut self, owner: usize, actions: ExportAction, url: &str) -> bool {
        if actions.contains(ExportAction::SAVE_AS) {
            self.begin_save_as(owner, actions, url);
            return true;
        }
        let save_requested = actions.intersects(ExportAction::ANY_SAVE);
        let copy_image_action = actions.contains(ExportAction::COPY_IMAGE);
        let error_subtype = if save_requested {
            IM_SUBTYPE_SAVE
        } else {
            IM_SUBTYPE_COPY
        };
        if let Err(error) = self.session.validate_image(actions) {
            let message = error.to_string();
            return self.fail_with(&message, error_subtype);
        }
        if self.startMode == 0 {
            self.push_progress(save_requested, copy_image_action);
        }

        let settings = config::load_settings();
        let preferred = settings
            .image_save
            .preferred_image_format
            .to_ascii_lowercase();
        let quality = settings.image_save.image_compression_quality.min(100) as i32;
        let mut resolved_url: Option<String> = if url.is_empty() {
            None
        } else {
            Some(normalize_url(url))
        };

        let mut saved_ok = false;
        let mut shared_bytes: Option<Vec<u8>> = None;
        if save_requested {
            let target = match resolved_url.clone() {
                Some(target) => target,
                None => match self.autosave_path(&settings) {
                    Ok(path) => {
                        let target = path_to_file_url(&path);
                        resolved_url = Some(target.clone());
                        target
                    }
                    Err(error) => {
                        let message = error.to_string();
                        return self.fail_with(&message, IM_SUBTYPE_SAVE);
                    }
                },
            };
            let suffix = suffix_for_url(&target, &preferred);
            let compression = writer_compression(&suffix).unwrap_or(-1);
            let bytes = match self.encode(&suffix, quality, compression) {
                Some(bytes) => bytes,
                None => {
                    let message =
                        self.writer_error_or("Cannot save screenshot. Error while writing file.");
                    return self.fail_with(&message, IM_SUBTYPE_SAVE);
                }
            };
            if copy_image_action && can_share_encoded_data(&suffix, &preferred) {
                shared_bytes = Some(bytes.clone());
            }
            if is_remote_url(&target) {
                let default_dir_url = settings.image_save.image_save_location.clone();
                let error = String::from(&qobject::remote_save(
                    &QByteArray::from(bytes.as_slice()),
                    &QString::from(target.as_str()),
                    &QString::from(default_dir_url.as_str()),
                ));
                if !error.is_empty() {
                    return self.fail_with(&error, IM_SUBTYPE_SAVE);
                }
            } else if let Err(error) = write_local_file_atomic(&path_from_url(&target), &bytes) {
                let message = error.to_string();
                return self.fail_with(&message, IM_SUBTYPE_SAVE);
            }
            self.session.mark_saved_not_in_temp();
            saved_ok = true;
        }

        let mut success = saved_ok;
        let mut copy_image = copy_image_action;
        if copy_image && qobject::clipboard_has_same_image(&self.image) {
            copy_image = false;
            success = true;
        }
        if copy_image {
            let mut file_name_base = resolved_url.as_ref().and_then(|url| url_file_name(url));
            if file_name_base.is_none() && self.session.image_saved_not_in_temp() {
                let last = &settings.image_save.last_image_save_location;
                if !last.is_empty() {
                    file_name_base = url_file_name(last);
                }
            }
            if file_name_base.is_none()
                && let Ok(path) = self.autosave_path(&settings)
            {
                file_name_base = path.file_name().map(|n| n.to_string_lossy().into_owned());
            }
            let mut suggested = file_name_base.unwrap_or_else(|| "Screenshot".to_string());
            if let Some(index) = suggested.rfind('.') {
                suggested.truncate(index);
            }
            if !suggested.is_empty() {
                suggested.push('.');
                suggested.push_str(&preferred);
            }
            let bytes = match shared_bytes.clone() {
                Some(bytes) => bytes,
                None => {
                    let clipboard_quality = if preferred == "png" { -1 } else { quality };
                    match self.encode(&preferred, clipboard_quality, -1) {
                        Some(bytes) => bytes,
                        None => {
                            let message = self.writer_error_or(
                                "Cannot save screenshot. Error while writing file.",
                            );
                            return self.fail_with(&message, IM_SUBTYPE_COPY);
                        }
                    }
                }
            };
            let mime_type = format!("image/{preferred}");
            qobject::clipboard_set_image(
                &self.image,
                &QByteArray::from(bytes.as_slice()),
                &QString::from(mime_type.as_str()),
                &QString::from(suggested.as_str()),
            );
            success = true;
        }

        let copy_path_wanted =
            should_copy_path(actions, saved_ok, settings.general.clipboard_group);
        let mut copy_path_path: Option<PathBuf> = None;
        if copy_path_wanted {
            let url_opt = if saved_ok {
                resolved_url.clone()
            } else if let Some(url) = resolved_url.clone() {
                Some(url)
            } else if self.session.image_saved_not_in_temp() {
                let last = &settings.image_save.last_image_save_location;
                if last.is_empty() {
                    None
                } else {
                    Some(last.clone())
                }
            } else {
                None
            };
            let (clipboard_text, local_path) = match url_opt {
                Some(target) => {
                    let text = if is_remote_url(&target) {
                        target.clone()
                    } else {
                        path_from_url(&target).to_string_lossy().into_owned()
                    };
                    (text, Some(path_from_url(&target)))
                }
                None => match self.temp_save_impl() {
                    Ok(path) => (path.to_string_lossy().into_owned(), Some(path)),
                    Err(error) => {
                        let message = error.to_string();
                        let subtype = if copy_image_action {
                            IM_SUBTYPE_COPY
                        } else {
                            IM_SUBTYPE_SAVE
                        };
                        return self.fail_with(&message, subtype);
                    }
                },
            };
            qobject::clipboard_set_text(&QString::from(clipboard_text.as_str()));
            copy_path_path = local_path;
            success = true;
        }

        if success {
            self.reset_error();
            if saved_ok && let Some(target) = &resolved_url {
                config::with_store(|store| {
                    store.settings_mut().image_save.last_image_save_location = target.clone();
                });
                let _ = config::save();
                qobject::add_recent_document(&QString::from(target.as_str()));
            }
            let mut exported_url = resolved_url
                .clone()
                .or_else(|| copy_path_path.as_ref().map(|path| path_to_file_url(path)));
            if exported_url.is_none()
                && copy_image_action
                && self.session.image_saved_not_in_temp()
                && !settings.image_save.last_image_save_location.is_empty()
            {
                exported_url = Some(settings.image_save.last_image_save_location.clone());
            }
            let exported_url = exported_url.unwrap_or_default();
            if saved_ok {
                let file_name = url_file_name(&exported_url).unwrap_or_default();
                let file_name_q = QString::from(file_name.as_str());
                crate::core::qobject::set_viewer_title(3, &file_name_q); // Saved
            }
            self.lastExportedUrl = QString::from(exported_url.as_str());
            self.lastExportedActions = actions.bits() as i32;
            self.exportCount += 1;
            if actions.contains(ExportAction::USER_ACTION)
                && settings.gui.quit_after_save_copy_export
            {
                qobject::close_all_windows();
            }
            if self.startMode == 0 {
                self.push_success_message(actions, saved_ok, copy_path_wanted, &exported_url);
            } else if !self.noNotify {
                let label = self.captureModeLabel.clone();
                let default_dir = settings.image_save.image_save_location.clone();
                qobject::notify_screenshot(
                    actions.bits() as i32,
                    &QString::from(exported_url.as_str()),
                    &label,
                    &QString::from(default_dir.as_str()),
                );
                self.pendingNotifications += 1;
                qobject::hold_event_loop();
                let timeout = self.notificationTimeoutMs.max(0);
                qobject::schedule_call(owner, timeout, &QString::from("notificationExpired"));
            } else if actions.contains(ExportAction::COPY_IMAGE) {
                qobject::schedule_call(owner, 250, &QString::from("allDoneTimeout"));
            } else {
                self.allDoneCount += 1;
            }
        }
        success
    }
}

macro_rules! sync_prop {
    ($obj:ident, $getter:ident, $field:ident, $signal:ident, $value:expr) => {{
        let new_value = $value;
        if *$obj.$getter() != new_value {
            $obj.as_mut().rust_mut().$field = new_value;
            $obj.as_mut().$signal();
        }
    }};
}

fn sync_export_props(mut obj: Pin<&mut qobject::ExportManager>) {
    let snapshot = {
        let object = obj.as_ref();
        let rust = object.rust();
        (
            rust.hasImage,
            rust.imageWidth,
            rust.imageHeight,
            rust.imageDevicePixelRatio,
            rust.session.image_saved_not_in_temp(),
            rust.lastError.clone(),
            rust.lastExportedUrl.clone(),
            rust.lastExportedActions,
            rust.exportCount,
            rust.tempFile.clone(),
            rust.allDoneCount,
            rust.pendingNotifications,
        )
    };
    sync_prop!(obj, hasImage, hasImage, hasImage_changed, snapshot.0);
    sync_prop!(obj, imageWidth, imageWidth, imageWidth_changed, snapshot.1);
    sync_prop!(
        obj,
        imageHeight,
        imageHeight,
        imageHeight_changed,
        snapshot.2
    );
    sync_prop!(
        obj,
        imageDevicePixelRatio,
        imageDevicePixelRatio,
        imageDevicePixelRatio_changed,
        snapshot.3
    );
    sync_prop!(
        obj,
        imageSavedNotInTemp,
        imageSavedNotInTemp,
        imageSavedNotInTemp_changed,
        snapshot.4
    );
    sync_prop!(obj, lastError, lastError, lastError_changed, snapshot.5);
    sync_prop!(
        obj,
        lastExportedUrl,
        lastExportedUrl,
        lastExportedUrl_changed,
        snapshot.6
    );
    sync_prop!(
        obj,
        lastExportedActions,
        lastExportedActions,
        lastExportedActions_changed,
        snapshot.7
    );
    sync_prop!(
        obj,
        exportCount,
        exportCount,
        exportCount_changed,
        snapshot.8
    );
    sync_prop!(obj, tempFile, tempFile, tempFile_changed, snapshot.9);
    sync_prop!(
        obj,
        allDoneCount,
        allDoneCount,
        allDoneCount_changed,
        snapshot.10
    );
    sync_prop!(
        obj,
        pendingNotifications,
        pendingNotifications,
        pendingNotifications_changed,
        snapshot.11
    );
}

fn owner_address(mut obj: Pin<&mut qobject::ExportManager>) -> usize {
    let pinned: Pin<&mut cxx_qt::QObject> = obj.as_mut().upcast_pin();
    let object: &cxx_qt::QObject = &pinned;
    object as *const cxx_qt::QObject as usize
}

impl cxx_qt::Initialize for qobject::ExportManager {
    fn initialize(mut self: Pin<&mut Self>) {
        let owner = owner_address(self.as_mut());
        qobject::register_export_manager(owner);
        sync_export_props(self.as_mut());
    }
}

impl qobject::ExportManager {
    pub fn set_image_from_file(mut self: Pin<&mut Self>, path: &QString) -> bool {
        let image = qobject::load_image(path);
        if qobject::image_is_null(&image) {
            {
                let mut rust = self.as_mut().rust_mut();
                rust.set_error("Cannot load image file.");
            }
            sync_export_props(self);
            return false;
        }
        let width = qobject::image_width(&image);
        let height = qobject::image_height(&image);
        let dpr = qobject::image_dpr(&image);
        {
            let mut rust = self.as_mut().rust_mut();
            let _ = rust.session.set_new_image_and_remove(true);
            rust.image = image;
            rust.hasImage = true;
            rust.imageWidth = width;
            rust.imageHeight = height;
            rust.imageDevicePixelRatio = dpr;
            rust.reset_error();
        }
        let scan_after_open = *self.startMode() != 1; // Background não escaneia QR.
        sync_export_props(self.as_mut());
        if scan_after_open {
            self.as_mut().scan_qr_code();
        }
        true
    }

    pub fn set_image(mut self: Pin<&mut Self>, image: &QVariant) {
        let null = qobject::image_is_null(image);
        let width = if null { 0 } else { qobject::image_width(image) };
        let height = if null {
            0
        } else {
            qobject::image_height(image)
        };
        let dpr = if null { 1.0 } else { qobject::image_dpr(image) };
        {
            let mut rust = self.as_mut().rust_mut();
            let _ = rust.session.set_new_image_and_remove(!null);
            rust.image = image.clone();
            rust.hasImage = !null;
            rust.imageWidth = width;
            rust.imageHeight = height;
            rust.imageDevicePixelRatio = dpr;
            rust.imageSavedNotInTemp = false;
            rust.tempFile = QString::from("");
        }
        sync_export_props(self);
    }

    pub fn current_image(&self) -> QVariant {
        self.rust().image.clone()
    }

    pub fn clear_image(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            let _ = rust.session.set_new_image_and_remove(false);
            rust.image = QVariant::default();
            rust.hasImage = false;
            rust.imageWidth = 0;
            rust.imageHeight = 0;
            rust.imageDevicePixelRatio = 1.0;
            rust.tempFile = QString::from("");
        }
        sync_export_props(self);
    }

    pub fn update_timestamp(mut self: Pin<&mut Self>) {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        let timestamp = Utc.timestamp_millis_opt(now_ms).single();
        self.as_mut().rust_mut().session.set_timestamp(timestamp);
    }

    pub fn set_timestamp(mut self: Pin<&mut Self>, msecs_since_epoch: i64) {
        let timestamp = Utc.timestamp_millis_opt(msecs_since_epoch).single();
        self.as_mut().rust_mut().session.set_timestamp(timestamp);
    }

    pub fn get_autosave_filename(mut self: Pin<&mut Self>) -> QString {
        let settings = config::load_settings();
        let result = {
            let rust = self.as_mut().rust_mut();
            rust.autosave_path(&settings)
        };
        match result {
            Ok(path) => {
                self.as_mut().rust_mut().reset_error();
                sync_export_props(self.as_mut());
                QString::from(path_to_file_url(&path).as_str())
            }
            Err(error) => {
                self.as_mut().rust_mut().set_error(&error.to_string());
                sync_export_props(self.as_mut());
                QString::from("")
            }
        }
    }

    pub fn temp_save(mut self: Pin<&mut Self>) -> QString {
        let result = self.as_mut().rust_mut().temp_save_impl();
        let out = match result {
            Ok(path) => QString::from(path_to_file_url(&path).as_str()),
            Err(_) => QString::from(""),
        };
        sync_export_props(self.as_mut());
        out
    }

    pub fn export_image(mut self: Pin<&mut Self>, actions: i32, url: &QString) -> bool {
        let owner = owner_address(self.as_mut());
        let action = ExportAction::from_bits(actions as u8);
        let url_string = String::from(url);
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_image_impl(owner, action, &url_string)
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().image_exported(exported_actions, exported_url);
        }
        result
    }

    pub fn open_default_screenshots_folder(mut self: Pin<&mut Self>) -> bool {
        let settings = config::load_settings();
        let url = settings.image_save.image_save_location.clone();
        let _ = ensure_location_exists(&url);
        let result = qobject::open_screenshots_folder(&QString::from(url.as_str()));
        sync_export_props(self.as_mut());
        result
    }

    pub fn save_as_finished(mut self: Pin<&mut Self>, accepted: bool, url: &QString) -> bool {
        let Some(pending) = self.as_mut().rust_mut().pendingSaveAs.take() else {
            return false;
        };
        let selected = String::from(url);
        let final_url = if accepted && !selected.is_empty() {
            selected
        } else {
            pending.original_url
        };
        let normalized = normalize_url(&final_url);
        config::with_store(|store| {
            store.settings_mut().image_save.last_image_save_as_location = normalized.clone();
        });
        let _ = config::save();
        let mut actions = pending.actions.without(ExportAction::SAVE_AS);
        if accepted {
            actions |= ExportAction::SAVE;
        } else {
            actions = actions.without(ExportAction::SAVE);
        }
        let owner = owner_address(self.as_mut());
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_image_impl(owner, actions, &final_url)
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().image_exported(exported_actions, exported_url);
        }
        result
    }

    pub fn temp_video_url(mut self: Pin<&mut Self>, filename: &QString) -> QString {
        let settings = config::load_settings();
        let filename_string = String::from(filename);
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.temp_video_url_impl(&filename_string, &settings)
        };
        let out = match result {
            Ok(path) => {
                self.as_mut().rust_mut().reset_error();
                QString::from(path_to_file_url(&path).as_str())
            }
            Err(error) => {
                self.as_mut().rust_mut().set_error(&error.to_string());
                QString::from("")
            }
        };
        sync_export_props(self.as_mut());
        out
    }

    pub fn export_video(
        mut self: Pin<&mut Self>,
        actions: i32,
        input_url: &QString,
        output_url: &QString,
    ) -> bool {
        let owner = owner_address(self.as_mut());
        let input = String::from(input_url);
        let output = String::from(output_url);
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_video_impl(owner, actions, &input, &output, None)
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().video_exported(exported_actions, exported_url);
        }
        result
    }

    pub fn export_recorded_video(
        mut self: Pin<&mut Self>,
        input_url: &QString,
        mode_label: &QString,
    ) -> QString {
        let owner = owner_address(self.as_mut());
        let input = String::from(input_url);
        let label = String::from(mode_label);
        let start_mode = match *self.startMode() {
            1 => spectacle_export::StartMode::Background,
            2 => spectacle_export::StartMode::Dbus,
            _ => spectacle_export::StartMode::Gui,
        };
        let settings = config::load_settings();
        let actions = spectacle_export::auto_export_actions(
            start_mode,
            spectacle_export::CliExportOptions::default(),
            spectacle_export::AutoExportSettings {
                video_mode: true,
                auto_save_image: settings.general.auto_save_image,
                clipboard_group: settings.general.clipboard_group,
            },
        ) | ExportAction::SAVE;
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_video_impl(owner, actions.bits() as i32, &input, "", Some(&label))
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        let exported = if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut()
                .video_exported(exported_actions, exported_url.clone());
            exported_url
        } else {
            QString::from("")
        };
        if result { exported } else { QString::from("") }
    }

    pub fn video_save_as_finished(mut self: Pin<&mut Self>, accepted: bool, url: &QString) -> bool {
        let Some(pending) = self.as_mut().rust_mut().pendingVideoSaveAs.take() else {
            return false;
        };
        let selected = String::from(url);
        let final_output = if accepted && !selected.is_empty() {
            selected
        } else {
            pending.output_url.clone()
        };
        let normalized = if accepted {
            normalize_url(&final_output)
        } else {
            String::new()
        };
        config::with_store(|store| {
            store.settings_mut().video_save.last_video_save_as_location = normalized.clone();
        });
        let _ = config::save();
        if !accepted {
            sync_export_props(self.as_mut());
            return false;
        }
        let actions = (pending.actions & !(ExportAction::SAVE_AS.bits() as i32))
            | ExportAction::SAVE.bits() as i32;
        let owner = owner_address(self.as_mut());
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_video_impl(owner, actions, &pending.input_url, &final_output, None)
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().video_exported(exported_actions, exported_url);
        }
        result
    }

    pub fn notification_expired(mut self: Pin<&mut Self>) {
        let schedule_done = {
            let mut rust = self.as_mut().rust_mut();
            if rust.pendingNotifications > 0 {
                rust.pendingNotifications -= 1;
            }
            rust.pendingNotifications == 0
        };
        sync_export_props(self.as_mut());
        if schedule_done {
            let owner = owner_address(self.as_mut());
            qobject::schedule_call(owner, 250, &QString::from("notificationLifecycleDone"));
        }
    }

    pub fn notification_lifecycle_done(mut self: Pin<&mut Self>) {
        qobject::release_event_loop();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.allDoneCount += 1;
        }
        sync_export_props(self.as_mut());
        self.as_mut().all_done();
    }

    pub fn all_done_timeout(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            rust.allDoneCount += 1;
        }
        sync_export_props(self.as_mut());
        self.as_mut().all_done();
    }

    pub fn print_image(mut self: Pin<&mut Self>) -> bool {
        let owner = owner_address(self.as_mut());
        let image = {
            let object = self.as_ref();
            object.rust().image.clone()
        };
        let result = if qobject::image_is_null(&image) {
            let mut rust = self.as_mut().rust_mut();
            rust.fail_with(
                "Printing failed. The printer failed to initialize.",
                IM_SUBTYPE_SAVE,
            )
        } else {
            let ok = qobject::open_print_dialog(owner, &image);
            if !ok {
                let mut rust = self.as_mut().rust_mut();
                rust.fail_with(
                    "Printing failed. The printer failed to initialize.",
                    IM_SUBTYPE_SAVE,
                )
            } else {
                ok
            }
        };
        sync_export_props(self.as_mut());
        result
    }

    pub fn print_finished(mut self: Pin<&mut Self>, success: bool) {
        {
            let mut rust = self.as_mut().rust_mut();
            if success {
                rust.reset_error();
            } else {
                rust.fail_with(
                    "Printing failed. The printer failed to initialize.",
                    IM_SUBTYPE_SAVE,
                );
            }
        }
        sync_export_props(self.as_mut());
    }

    pub fn image_applications(&self) -> QStringList {
        qobject::image_application_names()
    }

    pub fn open_in_application(mut self: Pin<&mut Self>, index: i32) -> bool {
        let owner = owner_address(self.as_mut());
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.open_in_application_impl(owner, index)
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().image_exported(exported_actions, exported_url);
        }
        result
    }

    pub fn open_with_dialog(mut self: Pin<&mut Self>) -> bool {
        let owner = owner_address(self.as_mut());
        let before = *self.exportCount();
        let before_all_done = *self.allDoneCount();
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.open_with_dialog_impl(owner)
        };
        sync_export_props(self.as_mut());
        if *self.allDoneCount() > before_all_done {
            self.as_mut().all_done();
        }
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().image_exported(exported_actions, exported_url);
        }
        result
    }

    pub fn share_image(mut self: Pin<&mut Self>) -> bool {
        let owner = owner_address(self.as_mut());
        let result = {
            let mut rust = self.as_mut().rust_mut();
            if !rust.session.image_present() {
                rust.fail_with("Cannot save an empty screenshot image.", IM_SUBTYPE_SHARE)
            } else {
                match rust.temp_save_impl() {
                    Ok(path) => {
                        let url = path_to_file_url(&path);
                        qobject::show_purpose_menu(owner, &QString::from(url.as_str()))
                    }
                    Err(error) => {
                        let message = error.to_string();
                        rust.fail_with(&message, IM_SUBTYPE_SHARE)
                    }
                }
            }
        };
        sync_export_props(self.as_mut());
        result
    }

    pub fn share_finished(mut self: Pin<&mut Self>, error: i32, message: &QString) {
        let message_string = String::from(message);
        {
            let mut rust = self.as_mut().rust_mut();
            if error == 0 {
                rust.reset_error();
            } else if error != 1 {
                let text = format!("There was a problem sharing the image: {message_string}");
                rust.set_error(&text);
                if rust.startMode == 0 {
                    rust.push_inline(&text, None, IM_TYPE_ERROR, IM_SUBTYPE_SHARE, 0, 0);
                }
            }
        }
        sync_export_props(self.as_mut());
    }

    pub fn drag_image(self: Pin<&mut Self>) -> QVariant {
        let object = self.as_ref();
        object.rust().image.clone()
    }

    pub fn scan_qr_code(mut self: Pin<&mut Self>) {
        let owner = owner_address(self.as_mut());
        let image = {
            let object = self.as_ref();
            object.rust().image.clone()
        };
        qobject::scan_qr_async(&image, owner);
    }

    pub fn qr_code_scanned(mut self: Pin<&mut Self>, content: &QVariant) {
        let text_string = qr_message_text(content);
        {
            let object = self.as_ref();
            object.rust().push_inline_variant(
                &text_string,
                content,
                IM_TYPE_POSITIVE,
                IM_SUBTYPE_SCAN,
                IM_CONTROL_COPY,
                0,
            );
        }
        sync_export_props(self.as_mut());
    }

    pub fn auto_export_actions(
        self: Pin<&mut Self>,
        copy_image: bool,
        copy_path: bool,
        output: bool,
        video_mode: bool,
    ) -> i32 {
        let start_mode = match *self.startMode() {
            1 => spectacle_export::StartMode::Background,
            2 => spectacle_export::StartMode::Dbus,
            _ => spectacle_export::StartMode::Gui,
        };
        let settings = config::load_settings();
        let actions = spectacle_export::auto_export_actions(
            start_mode,
            spectacle_export::CliExportOptions {
                output,
                copy_image,
                copy_path,
            },
            spectacle_export::AutoExportSettings {
                video_mode,
                auto_save_image: settings.general.auto_save_image,
                clipboard_group: settings.general.clipboard_group,
            },
        );
        actions.bits() as i32
    }

    pub fn notify_recording_saved(
        &self,
        actions: i32,
        save_url: &QString,
        recording_mode: i32,
        default_video_save_url: &QString,
    ) -> bool {
        let Some(mode) = spectacle_record::recording_mode_for_bit(recording_mode as u8) else {
            return false;
        };
        let label = QString::from(spectacle_record::recording_mode_label(mode));
        qobject::notify_recording(actions, save_url, &label, default_video_save_url);
        true
    }
}

fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Porta de `SpectacleCore.cpp`/`export_shim.cpp` (`qr_message_text`):
/// string vira HTML escapado com URLs http/https/ftp/file linkificadas;
/// qualquer outro tipo de conteúdo vira a mensagem de conteúdo binário.
fn qr_message_text(content: &QVariant) -> String {
    if content.type_name() == "QString" {
        let text: QString = content.value_or_default::<QString>();
        let text = String::from(&text);
        let escaped = html_escape(&text);
        static URL_RE: OnceLock<Regex> = OnceLock::new();
        let re = URL_RE.get_or_init(|| {
            Regex::new(r"(?i)(\b(https?|ftp|file)://[-A-Z0-9+&@#/%?=~_|!:,.;]*[-A-Z0-9+&@#/%=~_|])")
                .expect("regex de URL do QR valida")
        });
        let linked = re.replace_all(&escaped, "<a href=\"$1\">$1</a>");
        format!("<html>Code found: {linked}</html>")
    } else {
        "Found QR code with binary content.".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_message_text_linkifies_urls_and_escapes_html() {
        let content = QVariant::from(&QString::from(
            "Veja https://example.org/a?b=1 e ftp://files.example.org/f.txt e file:///tmp/x.png <fim>",
        ));
        assert_eq!(
            qr_message_text(&content),
            "<html>Code found: Veja <a href=\"https://example.org/a?b=1\">https://example.org/a?b=1</a> e \
             <a href=\"ftp://files.example.org/f.txt\">ftp://files.example.org/f.txt</a> e \
             <a href=\"file:///tmp/x.png\">file:///tmp/x.png</a> &lt;fim&gt;</html>"
        );
    }

    #[test]
    fn qr_message_text_binary_and_plain_string() {
        let binary = QVariant::from(&QByteArray::from(&[1u8, 2, 3][..]));
        assert_eq!(
            qr_message_text(&binary),
            "Found QR code with binary content."
        );
        let plain = QVariant::from(&QString::from("sem links"));
        assert_eq!(
            qr_message_text(&plain),
            "<html>Code found: sem links</html>"
        );
    }
}
