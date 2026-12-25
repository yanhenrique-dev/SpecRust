//! Spike F1: objeto QML `QmlSettings` em Rust (CXX-Qt 0.10) usando o
//! `spectacle-config` real e um formatter de data baseado em QLocale via shim C++.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "C++" {
        include!("cxxqt-settings/qlocale_shim.h");
        fn qt_format_date_token(msecs_since_epoch: i64, token: &QString) -> QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, autoSaveImage)]
        #[qproperty(bool, includePointer)]
        #[qproperty(QString, imageFilenameTemplate)]
        #[qproperty(QString, filenamePreview)]
        #[qproperty(QString, savedPath)]
        #[namespace = "spectacle_settings_spike"]
        type QmlSettings = super::QmlSettingsRust;

        #[qinvokable]
        #[cxx_name = "setAutoSave"]
        fn set_auto_save(self: Pin<&mut Self>, enabled: bool);

        #[qinvokable]
        #[cxx_name = "updateIncludePointer"]
        fn set_include_pointer(self: Pin<&mut Self>, enabled: bool);

        #[qinvokable]
        #[cxx_name = "setTemplate"]
        fn set_template(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "saveNow"]
        fn save_now(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "reportReady"]
        fn report_ready(&self, preview: &QString, auto_save: bool, saved: &QString);
    }
}

use std::cell::RefCell;
use std::path::PathBuf;
use std::pin::Pin;

use chrono::{DateTime, TimeZone, Timelike, Utc};
use cxx_qt_lib::QString;
use spectacle_config::{DefaultLocations, SettingsStore};
use spectacle_domain::{DateTimeFormatter, format_filename};

/// Implementação real da porta DateTimeFormatter usando QLocale do Qt.
struct QtLocaleDateFormatter;

impl DateTimeFormatter for QtLocaleDateFormatter {
    fn format_token(&self, timestamp: &DateTime<Utc>, token: &str) -> Option<String> {
        let token_q = QString::from(token);
        let formatted = qobject::qt_format_date_token(timestamp.timestamp_millis(), &token_q);
        Some(String::from(formatted))
    }
}

fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("SPECTACLE_SPIKE_CONFIG") {
        return PathBuf::from(path);
    }
    std::env::temp_dir().join("spectacle-settings-spike").join("spectaclerc")
}

fn preview_for(template: &str) -> String {
    // Mesmo timestamp do golden do Qt (2019-03-22T20:43:25.123Z).
    let timestamp = Utc
        .with_ymd_and_hms(2019, 3, 22, 20, 43, 25)
        .unwrap()
        .with_nanosecond(123_000_000)
        .unwrap();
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

#[allow(non_snake_case)]
pub struct QmlSettingsRust {
    autoSaveImage: bool,
    includePointer: bool,
    imageFilenameTemplate: QString,
    filenamePreview: QString,
    savedPath: QString,
    store: RefCell<SettingsStore>,
}

impl Default for QmlSettingsRust {
    fn default() -> Self {
        let path = config_path();
        let store = SettingsStore::open(&path, DefaultLocations::from_env())
            .unwrap_or_else(|_| SettingsStore::from_text("", DefaultLocations::from_env()));
        let settings = store.settings();
        let template = settings.image_save.image_filename_template.clone();
        let preview = preview_for(&template);
        Self {
            autoSaveImage: settings.general.auto_save_image,
            includePointer: settings.gui.include_pointer,
            imageFilenameTemplate: QString::from(template),
            filenamePreview: QString::from(preview),
            savedPath: QString::from(""),
            store: RefCell::new(store),
        }
    }
}

impl qobject::QmlSettings {
    pub fn set_auto_save(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().store.borrow_mut().settings_mut().general.auto_save_image = enabled;
        self.as_mut().set_autoSaveImage(enabled);
    }

    pub fn set_include_pointer(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().store.borrow_mut().settings_mut().gui.include_pointer = enabled;
        self.as_mut().set_includePointer(enabled);
    }

    pub fn set_template(mut self: Pin<&mut Self>, value: &QString) {
        let template_string = String::from(value);
        let preview = preview_for(&template_string);
        self.as_mut()
            .store
            .borrow_mut()
            .settings_mut()
            .image_save
            .image_filename_template = template_string.clone();
        self.as_mut().set_imageFilenameTemplate(value.clone());
        self.as_mut().set_filenamePreview(QString::from(preview));
    }

    pub fn save_now(mut self: Pin<&mut Self>) -> bool {
        let result = self.as_mut().store.borrow_mut().save();
        match result {
            Ok(()) => {
                self.as_mut()
                    .set_savedPath(QString::from(config_path().to_string_lossy().as_ref()));
                true
            }
            Err(error) => {
                eprintln!("SPIKE_SETTINGS_SAVE_ERROR: {error}");
                false
            }
        }
    }

    pub fn report_ready(&self, preview: &QString, auto_save: bool, saved: &QString) {
        println!(
            "SPIKE_SETTINGS_READY preview={} auto_save={} saved={}",
            String::from(preview.clone()),
            auto_save,
            String::from(saved.clone())
        );
    }
}
