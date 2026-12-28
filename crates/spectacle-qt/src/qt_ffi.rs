//! Bindings Rust para APIs Qt sem cobertura no cxx-qt-lib (QLocale), dados de
//! tela/plataforma e caminho de configuração. Os thunks em `cpp/qt_ffi.cpp`
//! são apenas adaptadores de tipo (como o cxx-qt-lib faz internamente); a
//! lógica fica em Rust.
//!
//! As funções `extern "Rust"` (`spectacle_qt_format_date_token` e
//! `spectacle_qt_config_path`) ficam disponíveis ao C++ via
//! `spectacle-qt/src/qt_ffi.cxx.h`.
#![allow(unsafe_code)]

use cxx_qt_lib::{QDateTime, QString, QTimeZone};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qdatetime.h");
        type QDateTime = cxx_qt_lib::QDateTime;

        include!("spectacle-qt/cpp/qt_ffi.h");
        #[namespace = ""]
        type QLocale;

        #[cxx_name = "spectacle_qt_locale_system"]
        fn locale_system() -> UniquePtr<QLocale>;
        #[cxx_name = "spectacle_qt_locale_from_name"]
        fn locale_from_name(name: &QString) -> UniquePtr<QLocale>;
        #[cxx_name = "spectacle_qt_locale_format_datetime"]
        fn locale_format_datetime(locale: &QLocale, dt: &QDateTime, token: &QString) -> QString;
        #[cxx_name = "spectacle_qt_locale_native_language_name"]
        fn locale_native_language_name(locale: &QLocale) -> QString;
        #[cxx_name = "spectacle_qt_locale_language_name"]
        fn locale_language_name(locale: &QLocale) -> QString;

        #[cxx_name = "spectacle_qt_screen_entries"]
        fn screen_entries_raw() -> QStringList;
        #[cxx_name = "spectacle_qt_platform_name"]
        fn platform_name_raw() -> QString;
        #[cxx_name = "spectacle_qt_device_pixel_ratio"]
        fn device_pixel_ratio_raw() -> f64;
        #[cxx_name = "spectacle_qt_set_desktop_file_name"]
        fn set_desktop_file_name_raw(name: &QString);
    }

    extern "Rust" {
        #[cxx_name = "spectacle_qt_format_date_token"]
        fn format_date_token_cpp(msecs_since_epoch: i64, token: &QString) -> QString;
        #[cxx_name = "spectacle_qt_config_path"]
        fn config_path_cpp() -> QString;
    }
}

/// `QLocale::system().toString(QDateTime::fromMSecsSinceEpoch(ms, UTC), token)`.
/// Código C++ (testes Qt) chama via `spectacle_qt_format_date_token` no header
/// gerado; Rust chama [`format_date_token`].
pub fn format_date_token_cpp(msecs_since_epoch: i64, token: &QString) -> QString {
    let tz = QTimeZone::utc();
    let Some(tz_ref) = tz.as_ref() else {
        return QString::default();
    };
    let dt = QDateTime::from_msecs_since_epoch(msecs_since_epoch, tz_ref);
    let locale = qobject::locale_system();
    let Some(locale_ref) = locale.as_ref() else {
        return QString::default();
    };
    qobject::locale_format_datetime(locale_ref, &dt, token)
}

/// `config::config_path()` (SPECTACLE_CONFIG, XDG_CONFIG_HOME ou HOME).
pub fn config_path_cpp() -> QString {
    QString::from(crate::config::config_path().to_string_lossy().as_ref())
}

pub fn format_date_token(msecs_since_epoch: i64, token: &str) -> String {
    String::from(&format_date_token_cpp(
        msecs_since_epoch,
        &QString::from(token),
    ))
}

pub fn locale_native_language_name(iso_code: &str) -> String {
    let locale = qobject::locale_from_name(&QString::from(iso_code));
    match locale.as_ref() {
        Some(locale) => String::from(&qobject::locale_native_language_name(locale)),
        None => String::new(),
    }
}

pub fn locale_language_name(iso_code: &str) -> String {
    let locale = qobject::locale_from_name(&QString::from(iso_code));
    match locale.as_ref() {
        Some(locale) => String::from(&qobject::locale_language_name(locale)),
        None => String::new(),
    }
}

pub fn screen_entries() -> Vec<String> {
    let list = qobject::screen_entries_raw();
    list.iter().map(String::from).collect()
}

pub fn platform_name() -> String {
    String::from(&qobject::platform_name_raw())
}

pub fn device_pixel_ratio() -> f64 {
    qobject::device_pixel_ratio_raw()
}

pub fn set_desktop_file_name(name: &str) {
    if !name.is_empty() {
        qobject::set_desktop_file_name_raw(&QString::from(name));
    }
}
