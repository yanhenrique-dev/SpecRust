//! QML singleton `OcrPreferences` backing the General → OCR Preferences
//! section (port of `GeneralOptionsPage` OCR widgets + `OcrLanguageSelector` +
//! `SettingsDialog` OCR hooks). All selection/limit logic lives in the pure
//! `spectacle_ocr::LanguageSelector`; this module only bridges config/core.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use crate::config;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/core_factory.h");
        #[cxx_name = "spectacle_qt_core_ocr_available"]
        fn core_ocr_available() -> bool;
        #[cxx_name = "spectacle_qt_core_ocr_status"]
        fn core_ocr_status() -> i32;
        #[cxx_name = "spectacle_qt_core_ocr_language_codes"]
        fn core_ocr_language_codes() -> QStringList;
        #[cxx_name = "spectacle_qt_core_ocr_language_names"]
        fn core_ocr_language_names() -> QStringList;
        #[cxx_name = "spectacle_qt_core_set_ocr_config_sync_suspended"]
        fn core_set_ocr_config_sync_suspended(suspended: bool);
        #[cxx_name = "spectacle_qt_core_ocr_config_sync_suspended"]
        fn core_ocr_config_sync_suspended() -> bool;
        #[cxx_name = "spectacle_qt_settings_sync_ocr"]
        fn settings_sync_ocr(close_after_ocr: bool, languages: &QStringList);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, revision, READ, NOTIFY)]
        #[qproperty(bool, closeAfterOcr, READ, WRITE = write_close_after_ocr, NOTIFY)]
        type OcrPreferences = super::OcrPreferencesRust;

        #[qinvokable]
        #[cxx_name = "beginEdit"]
        fn begin_edit(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "syncStatus"]
        fn sync_status(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "apply"]
        fn apply(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "cancelEdit"]
        fn cancel_edit(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "applyDefaults"]
        fn apply_defaults(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "hasChanges"]
        fn has_changes(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "isDefault"]
        fn is_default(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "available"]
        fn available(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "processing"]
        fn processing(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "languageCodes"]
        fn language_codes(self: Pin<&mut Self>) -> QStringList;

        #[qinvokable]
        #[cxx_name = "languageName"]
        fn language_name(self: Pin<&mut Self>, code: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "isLanguageChecked"]
        fn is_language_checked(self: Pin<&mut Self>, code: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "isLanguageEnabled"]
        fn is_language_enabled(self: Pin<&mut Self>, code: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "setLanguageChecked"]
        fn set_language_checked(self: Pin<&mut Self>, code: &QString, checked: bool);

        #[qinvokable]
        #[cxx_name = "writeCloseAfterOcr"]
        fn write_close_after_ocr(self: Pin<&mut Self>, value: bool);

        #[qinvokable]
        #[cxx_name = "setTestLanguages"]
        fn set_test_languages(self: Pin<&mut Self>, codes: &QStringList, names: &QStringList);

        #[qinvokable]
        #[cxx_name = "clearTestLanguages"]
        fn clear_test_languages(self: Pin<&mut Self>);
    }

    impl cxx_qt::Initialize for OcrPreferences {}
}

impl cxx_qt::Initialize for qobject::OcrPreferences {
    fn initialize(self: Pin<&mut Self>) {}
}

#[allow(non_snake_case)]
#[derive(Default)]
pub struct OcrPreferencesRust {
    pub revision: i32,
    pub closeAfterOcr: bool,
    selector: spectacle_ocr::LanguageSelector,
    saved_close_after_ocr: bool,
    editing: bool,
    available: bool,
    processing: bool,
    languages: BTreeMap<String, String>,
    test_languages: Option<BTreeMap<String, String>>,
}

fn qstringlist_to_strings(values: &QStringList) -> Vec<String> {
    values.iter().map(String::from).collect()
}

fn strings_to_qstringlist(values: &[String]) -> QStringList {
    let qstrings: Vec<QString> = values
        .iter()
        .map(|value| QString::from(value.as_str()))
        .collect();
    qstrings.iter().collect()
}

fn load_core_languages() -> BTreeMap<String, String> {
    let codes = qobject::core_ocr_language_codes();
    let names = qobject::core_ocr_language_names();
    let mut map = BTreeMap::new();
    for (code, name) in codes.iter().zip(names.iter()) {
        map.insert(String::from(code), String::from(name));
    }
    map
}

fn current_languages(rust: &OcrPreferencesRust) -> BTreeMap<String, String> {
    rust.test_languages
        .clone()
        .unwrap_or_else(|| rust.languages.clone())
}

fn refresh_from_core(rust: &mut OcrPreferencesRust) {
    rust.languages = load_core_languages();
    rust.available = qobject::core_ocr_available() || rust.test_languages.is_some();
    rust.processing = qobject::core_ocr_status() == 1;
    let settings = config::load_settings();
    let languages = current_languages(rust);
    rust.selector = spectacle_ocr::LanguageSelector::new(
        &languages,
        &settings.general.ocr_languages,
        rust.processing,
    );
    rust.saved_close_after_ocr = settings.general.close_after_ocr;
    rust.closeAfterOcr = settings.general.close_after_ocr;
}

impl qobject::OcrPreferences {
    fn bump(mut self: Pin<&mut Self>) {
        let revision = {
            let mut rust = self.as_mut().rust_mut();
            rust.revision = rust.revision.wrapping_add(1);
            rust.revision
        };
        let _ = revision;
        self.as_mut().revision_changed();
    }

    pub fn begin_edit(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            rust.editing = true;
            refresh_from_core(&mut rust);
        }
        qobject::core_set_ocr_config_sync_suspended(true);
        eprintln!(
            "OCR_PREFS begin available={} processing={} suspended={}",
            self.as_ref().rust().available,
            self.as_ref().rust().processing,
            qobject::core_ocr_config_sync_suspended()
        );
        self.as_mut().bump();
    }

    pub fn sync_status(mut self: Pin<&mut Self>) {
        let available =
            qobject::core_ocr_available() || self.as_ref().rust().test_languages.is_some();
        let processing = qobject::core_ocr_status() == 1;
        let changed = {
            let this = self.as_ref();
            let rust = this.rust();
            rust.available != available || rust.processing != processing
        };
        if !changed {
            return;
        }
        let settings = config::load_settings();
        let editing = self.as_ref().rust().editing;
        let languages = {
            let this = self.as_ref();
            let rust = this.rust();
            current_languages(rust)
        };
        {
            let mut rust = self.as_mut().rust_mut();
            rust.languages = load_core_languages();
            rust.available = available;
            rust.processing = processing;
            if processing {
                rust.selector.set_processing(true);
            } else if editing {
                rust.selector
                    .refresh(&languages, &settings.general.ocr_languages, false);
            } else {
                rust.selector.set_processing(false);
            }
        }
        self.as_mut().bump();
    }

    pub fn apply(mut self: Pin<&mut Self>) -> bool {
        let processing = {
            let this = self.as_ref();
            let rust = this.rust();
            rust.processing || qobject::core_ocr_status() == 1
        };
        if processing {
            return false;
        }
        let (language_change, close_change, close_after_ocr) = {
            let mut rust = self.as_mut().rust_mut();
            let close_after_ocr = rust.closeAfterOcr;
            let close_change = close_after_ocr != rust.saved_close_after_ocr;
            let saved = rust.selector.save_settings();
            (saved.is_some(), close_change, close_after_ocr)
        };
        if language_change || close_change {
            let saved_languages = {
                let this = self.as_ref();
                let rust = this.rust();
                rust.selector.saved_languages().to_vec()
            };
            config::with_store(|store| {
                if language_change {
                    store.settings_mut().general.ocr_languages = saved_languages.clone();
                }
                if close_change {
                    store.settings_mut().general.close_after_ocr = close_after_ocr;
                }
                let _ = store.save();
            });
            let settings_languages_q = strings_to_qstringlist(&saved_languages);
            qobject::settings_sync_ocr(close_after_ocr, &settings_languages_q);
        }
        // Resume OCR config sync; if settings languages changed while
        // suspended, OcrManager resume applies them to the worker.
        qobject::core_set_ocr_config_sync_suspended(false);
        self.as_mut().rust_mut().saved_close_after_ocr = close_after_ocr;
        eprintln!(
            "OCR_PREFS apply langChanged={} closeChanged={} closeAfterOcr={} suspended={}",
            language_change,
            close_change,
            close_after_ocr,
            qobject::core_ocr_config_sync_suspended()
        );
        self.as_mut().bump();
        true
    }

    pub fn cancel_edit(mut self: Pin<&mut Self>) {
        qobject::core_set_ocr_config_sync_suspended(false);
        let settings = config::load_settings();
        let (languages, processing) = {
            let this = self.as_ref();
            let rust = this.rust();
            (current_languages(rust), rust.processing)
        };
        {
            let mut rust = self.as_mut().rust_mut();
            rust.editing = false;
            rust.selector = spectacle_ocr::LanguageSelector::new(
                &languages,
                &settings.general.ocr_languages,
                processing,
            );
            rust.saved_close_after_ocr = settings.general.close_after_ocr;
            rust.closeAfterOcr = settings.general.close_after_ocr;
        }
        eprintln!(
            "OCR_PREFS cancel suspended={}",
            qobject::core_ocr_config_sync_suspended()
        );
        self.as_mut().bump();
    }

    pub fn apply_defaults(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            if rust.selector.is_processing() {
                return;
            }
            rust.selector.apply_defaults();
            rust.closeAfterOcr = false;
        }
        self.as_mut().bump();
    }

    pub fn has_changes(self: Pin<&mut Self>) -> bool {
        let this = self.as_ref();
        let rust = this.rust();
        rust.selector.has_changes() || rust.closeAfterOcr != rust.saved_close_after_ocr
    }

    pub fn is_default(self: Pin<&mut Self>) -> bool {
        let this = self.as_ref();
        let rust = this.rust();
        rust.selector.is_default() && !rust.closeAfterOcr
    }

    pub fn available(self: Pin<&mut Self>) -> bool {
        self.as_ref().rust().available
    }

    pub fn processing(self: Pin<&mut Self>) -> bool {
        self.as_ref().rust().processing
    }

    pub fn language_codes(self: Pin<&mut Self>) -> QStringList {
        let items = self.as_ref().rust().selector.items();
        let codes: Vec<String> = items.into_iter().map(|item| item.code).collect();
        strings_to_qstringlist(&codes)
    }

    pub fn language_name(self: Pin<&mut Self>, code: &QString) -> QString {
        let code = String::from(code);
        let name = self
            .as_ref()
            .rust()
            .selector
            .items()
            .into_iter()
            .find(|item| item.code == code)
            .map(|item| item.name)
            .unwrap_or(code);
        QString::from(name.as_str())
    }

    pub fn is_language_checked(self: Pin<&mut Self>, code: &QString) -> bool {
        let code = String::from(code);
        self.as_ref().rust().selector.is_checked(&code)
    }

    pub fn is_language_enabled(self: Pin<&mut Self>, code: &QString) -> bool {
        let code = String::from(code);
        self.as_ref().rust().selector.is_enabled(&code)
    }

    pub fn set_language_checked(mut self: Pin<&mut Self>, code: &QString, checked: bool) {
        let code_string = String::from(code);
        let accepted = {
            let mut rust = self.as_mut().rust_mut();
            rust.selector.toggle(&code_string, checked)
        };
        eprintln!(
            "OCR_PREFS languageToggle code={} checked={} accepted={} selected={:?}",
            code_string,
            checked,
            accepted,
            self.as_ref().rust().selector.selected_languages()
        );
        self.as_mut().bump();
    }

    pub fn write_close_after_ocr(mut self: Pin<&mut Self>, value: bool) {
        let changed = {
            let mut rust = self.as_mut().rust_mut();
            if rust.closeAfterOcr != value {
                rust.closeAfterOcr = value;
                true
            } else {
                false
            }
        };
        if changed {
            self.as_mut().closeAfterOcr_changed();
            self.as_mut().bump();
        }
    }

    pub fn set_test_languages(mut self: Pin<&mut Self>, codes: &QStringList, names: &QStringList) {
        let codes_v = qstringlist_to_strings(codes);
        let names_v = qstringlist_to_strings(names);
        let mut map = BTreeMap::new();
        for (code, name) in codes_v.into_iter().zip(names_v) {
            map.insert(code, name);
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.test_languages = Some(map);
            rust.available = true;
        }
        self.as_mut().bump();
    }

    pub fn clear_test_languages(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            rust.test_languages = None;
        }
        self.as_mut().sync_status();
        self.as_mut().bump();
    }
}
