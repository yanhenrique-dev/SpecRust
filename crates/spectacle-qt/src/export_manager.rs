//! QML singleton `ExportManager` (F4): ponte CXX-Qt sobre `spectacle-export`
//! com Save/SaveAs/CopyImage/CopyPath, diálogo `QFileDialog`, clipboard via
//! `export_shim.cpp` e encode por `QImageWriter` (Quality/Compression e
//! `scaledImageFromSubGeometry`).
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::pin::Pin;

use chrono::{TimeZone, Utc};
use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QByteArray, QString, QVariant};
use spectacle_config::Settings;
use spectacle_config::settings::{file_url_to_path, path_to_file_url};
use spectacle_domain::ExportAction;
use spectacle_domain::filename_engine::format_filename;
use spectacle_export::{
    ExportError, ExportSession, TempWorkspace, autosave_filename, can_share_encoded_data,
    ensure_location_exists, image_file_suffix, should_copy_path, write_local_file_atomic,
    write_temp_file, writer_compression,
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
        include!("spectacle-qt/export_shim.h");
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
        type ExportManager = super::ExportManagerRust;

        #[qsignal]
        #[cxx_name = "imageExported"]
        fn image_exported(self: Pin<&mut ExportManager>, actions: i32, url: QString);

        #[qinvokable]
        #[cxx_name = "setImageFromFile"]
        fn set_image_from_file(self: Pin<&mut Self>, path: &QString) -> bool;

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
    }

    impl cxx_qt::Initialize for ExportManager {}
}

struct PendingSaveAs {
    actions: ExportAction,
    original_url: String,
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
    workspace: Option<TempWorkspace>,
    pendingSaveAs: Option<PendingSaveAs>,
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
            workspace: None,
            pendingSaveAs: None,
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
        self.lastError = QString::from(message);
    }

    fn reset_error(&mut self) {
        self.lastError = QString::from("");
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

    fn export_image_impl(&mut self, owner: usize, actions: ExportAction, url: &str) -> bool {
        if actions.contains(ExportAction::SAVE_AS) {
            self.begin_save_as(owner, actions, url);
            return true;
        }
        if let Err(error) = self.session.validate_image(actions) {
            self.set_error(&error.to_string());
            return false;
        }
        let settings = config::load_settings();
        let preferred = settings
            .image_save
            .preferred_image_format
            .to_ascii_lowercase();
        let quality = settings.image_save.image_compression_quality.min(100) as i32;
        let mut resolved_path: Option<PathBuf> = if url.is_empty() {
            None
        } else if is_remote_url(url) {
            // KIO remoto entra junto com o shim KIO; mantém a mensagem do C++.
            self.set_error(&ExportError::RemoteUpload.to_string());
            return false;
        } else {
            Some(path_from_url(url))
        };

        let save_requested = actions.intersects(ExportAction::ANY_SAVE);
        let mut saved_ok = false;
        let mut shared_bytes: Option<Vec<u8>> = None;
        if save_requested {
            let path = match resolved_path.clone() {
                Some(path) => path,
                None => match self.autosave_path(&settings) {
                    Ok(path) => {
                        resolved_path = Some(path.clone());
                        path
                    }
                    Err(error) => {
                        self.set_error(&error.to_string());
                        return false;
                    }
                },
            };
            let suffix = image_file_suffix(&path, &preferred);
            let compression = writer_compression(&suffix).unwrap_or(-1);
            let bytes = match self.encode(&suffix, quality, compression) {
                Some(bytes) => bytes,
                None => {
                    let message =
                        self.writer_error_or("Cannot save screenshot. Error while writing file.");
                    self.set_error(&message);
                    return false;
                }
            };
            if actions.contains(ExportAction::COPY_IMAGE)
                && can_share_encoded_data(&suffix, &preferred)
            {
                shared_bytes = Some(bytes.clone());
            }
            if let Err(error) = write_local_file_atomic(&path, &bytes) {
                self.set_error(&error.to_string());
                return false;
            }
            self.session.mark_saved_not_in_temp();
            saved_ok = true;
        }

        let mut success = saved_ok;
        let mut copy_image = actions.contains(ExportAction::COPY_IMAGE);
        if copy_image && qobject::clipboard_has_same_image(&self.image) {
            copy_image = false;
            success = true;
        }
        if copy_image {
            let mut file_name_base = resolved_path
                .as_ref()
                .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()));
            if file_name_base.is_none() && self.session.image_saved_not_in_temp() {
                let last = &settings.image_save.last_image_save_location;
                if !last.is_empty() {
                    file_name_base = path_from_url(last)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned());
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
                            self.set_error(&message);
                            return false;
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
            let path_opt = if saved_ok {
                resolved_path.clone()
            } else if let Some(path) = resolved_path.clone() {
                Some(path)
            } else if self.session.image_saved_not_in_temp() {
                let last = &settings.image_save.last_image_save_location;
                if last.is_empty() {
                    None
                } else {
                    Some(path_from_url(last))
                }
            } else {
                None
            };
            let path = match path_opt {
                Some(path) => path,
                None => match self.temp_save_impl() {
                    Ok(path) => path,
                    Err(error) => {
                        self.set_error(&error.to_string());
                        return false;
                    }
                },
            };
            let path_string = path.to_string_lossy().into_owned();
            qobject::clipboard_set_text(&QString::from(path_string.as_str()));
            copy_path_path = Some(path);
            success = true;
        }

        if success {
            self.reset_error();
            if saved_ok && let Some(path) = &resolved_path {
                let url = path_to_file_url(path);
                config::with_store(|store| {
                    store.settings_mut().image_save.last_image_save_location = url;
                });
                let _ = config::save();
            }
            let exported_path = resolved_path.clone().or(copy_path_path);
            let exported_url = exported_path
                .map(|path| path_to_file_url(&path))
                .unwrap_or_default();
            self.lastExportedUrl = QString::from(exported_url.as_str());
            self.lastExportedActions = actions.bits() as i32;
            self.exportCount += 1;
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
}

fn owner_address(mut obj: Pin<&mut qobject::ExportManager>) -> usize {
    let pinned: Pin<&mut cxx_qt::QObject> = obj.as_mut().upcast_pin();
    let object: &cxx_qt::QObject = &pinned;
    object as *const cxx_qt::QObject as usize
}

impl cxx_qt::Initialize for qobject::ExportManager {
    fn initialize(mut self: Pin<&mut Self>) {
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
        sync_export_props(self);
        true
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
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_image_impl(owner, action, &url_string)
        };
        sync_export_props(self.as_mut());
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().image_exported(exported_actions, exported_url);
        }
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
        let result = {
            let mut rust = self.as_mut().rust_mut();
            rust.export_image_impl(owner, actions, &final_url)
        };
        sync_export_props(self.as_mut());
        if *self.exportCount() > before {
            let exported_actions = *self.lastExportedActions();
            let exported_url = self.lastExportedUrl().clone();
            self.as_mut().image_exported(exported_actions, exported_url);
        }
        result
    }
}
