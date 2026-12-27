//! Ponte Rust ↔ KI18n (domínio `spectacle`) para strings de menus, erros,
//! notificações e títulos fora do QML (I18N-03/04/07/13).
#![allow(unsafe_code)]

use cxx_qt_lib::QString;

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
        #[cxx_name = "spectacle_qt_i18n_text"]
        fn i18n_text(context: &QString, text: &QString) -> QString;
        #[cxx_name = "spectacle_qt_i18n_text_plural"]
        fn i18n_text_plural(
            context: &QString,
            singular: &QString,
            plural: &QString,
            n: i32,
        ) -> QString;
        #[cxx_name = "spectacle_qt_i18n_text_any"]
        fn i18n_text_any(text: &QString) -> QString;
        #[cxx_name = "spectacle_qt_i18n_available_languages"]
        fn i18n_available_languages() -> QStringList;
        #[cxx_name = "spectacle_qt_i18n_add_locale_dir"]
        fn i18n_add_locale_dir(path: &QString);
        #[cxx_name = "spectacle_qt_i18n_apply_language"]
        fn i18n_apply_language(language: &QString);
    }
}

/// Traduz `text` com contexto (`""` = sem contexto).
pub fn tr(context: &str, text: &str) -> String {
    let context_q = QString::from(context);
    let text_q = QString::from(text);
    String::from(&qobject::i18n_text(&context_q, &text_q))
}

pub fn tr_plural(context: &str, singular: &str, plural: &str, n: i32) -> String {
    let context_q = QString::from(context);
    let singular_q = QString::from(singular);
    let plural_q = QString::from(plural);
    String::from(&qobject::i18n_text_plural(
        &context_q,
        &singular_q,
        &plural_q,
        n,
    ))
}

/// Traduz tentando o contexto vazio e os contextos usuais do catálogo.
pub fn tr_any(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let text_q = QString::from(text);
    String::from(&qobject::i18n_text_any(&text_q))
}

pub fn available_languages() -> Vec<String> {
    let list = qobject::i18n_available_languages();
    list.iter().map(String::from).collect()
}

pub fn add_locale_dir(path: &str) {
    let path_q = QString::from(path);
    qobject::i18n_add_locale_dir(&path_q);
}

pub fn apply_language(language: &str) {
    let language_q = QString::from(language);
    qobject::i18n_apply_language(&language_q);
}
