//! Singletons QML de menu (porta das classes C++ SpectacleMenu e
//! subclasses sobre um shim QMenu mínimo em menu_shim.cpp).
//!
//! Superfície QML: propriedade visible (leitura/escrita com notify) e
//! popup(item). Ao disparar uma ação, o shim invoca
//! menuActionTriggered(index, checked); ao fechar, menuClosed().
//! Ações ainda sem backend real (exportar, ajuda, preferências) apenas
//! registram log — a fiação completa entra em F4/F7.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QList, QString, QStringList};

use crate::config;
use crate::i18n::tr;

const SECTION_PREFIX: &str = "\u{1}section:";
const SEPARATOR_TEXT: &str = "\u{1}separator";
const SUBMENU_PREFIX: &str = "\u{1}submenu:";
const SUBITEM_PREFIX: &str = "\u{1}subitem:";
const DELAY_PREFIX: &str = "\u{1}delay:";
const ENDSUBMENU_TEXT: &str = "\u{1}endsubmenu";
const OCR_KIND_BASE: i32 = 10_000;
const HELP_KIND_BASE: i32 = 20;

#[derive(Debug, Clone)]
struct MenuEntry {
    text: String,
    tooltip: String,
    shortcut: String,
    /// -1 não verificável, 0 desmarcado, 1 marcado.
    state: i32,
    enabled: bool,
    kind: i32,
}

impl MenuEntry {
    fn tip(mut self, tooltip: &str) -> Self {
        self.tooltip = tooltip.to_owned();
        self
    }

    fn shortcut(mut self, shortcut: &str) -> Self {
        self.shortcut = shortcut.to_owned();
        self
    }
}

fn section(text: &str) -> MenuEntry {
    MenuEntry {
        text: format!("{SECTION_PREFIX}{text}"),
        tooltip: String::new(),
        shortcut: String::new(),
        state: -1,
        enabled: true,
        kind: 0,
    }
}

fn separator() -> MenuEntry {
    MenuEntry {
        text: SEPARATOR_TEXT.to_owned(),
        tooltip: String::new(),
        shortcut: String::new(),
        state: -1,
        enabled: true,
        kind: 0,
    }
}

fn action(text: impl Into<String>, state: i32, enabled: bool, kind: i32) -> MenuEntry {
    MenuEntry {
        text: text.into(),
        tooltip: String::new(),
        shortcut: String::new(),
        state,
        enabled,
        kind,
    }
}

fn delay_entry(seconds: f64, enabled: bool) -> MenuEntry {
    let seconds = if seconds.is_finite() {
        seconds.clamp(0.0, 999.0)
    } else {
        0.0
    };
    action(format!("{DELAY_PREFIX}{seconds}"), -1, enabled, 6)
}

/// Entradas do Help (Handbook, What's This?, Report Bug, Switch Language,
/// About Spectacle, About KDE); `prefix` permite aninhar como submenu.
fn help_entries(prefix: &str, kind_base: i32) -> Vec<MenuEntry> {
    vec![
        action(
            format!("{prefix}{}", tr("@action", "Spectacle Handbook")),
            -1,
            true,
            kind_base + 1,
        ),
        action(
            format!("{prefix}{}", tr("@action", "What's This?")),
            -1,
            true,
            kind_base + 2,
        ),
        action(
            format!("{prefix}{}", tr("@action", "Report Bug…")),
            -1,
            true,
            kind_base + 3,
        ),
        action(
            format!("{prefix}{}", tr("@action", "Switch Application Language…")),
            -1,
            true,
            kind_base + 4,
        ),
        action(format!("{prefix}{SEPARATOR_TEXT}"), -1, true, 0),
        action(
            format!("{prefix}{}", tr("@action", "About Spectacle…")),
            -1,
            true,
            kind_base + 5,
        ),
        action(
            format!("{prefix}{}", tr("@action", "About KDE…")),
            -1,
            true,
            kind_base + 6,
        ),
    ]
}

fn show_entries(owner: usize, anchor: *mut cxx_qt::QObject, menu_kind: i32, entries: &[MenuEntry]) {
    let qtexts: Vec<QString> = entries
        .iter()
        .map(|e| QString::from(e.text.as_str()))
        .collect();
    let texts: QStringList = qtexts.iter().collect();
    let checked: QList<i32> = entries.iter().map(|e| e.state).collect();
    let enabled: QList<i32> = entries
        .iter()
        .map(|e| if e.enabled { 1 } else { 0 })
        .collect();
    let qtooltips: Vec<QString> = entries
        .iter()
        .map(|e| QString::from(e.tooltip.as_str()))
        .collect();
    let tooltips: QStringList = qtooltips.iter().collect();
    let qshortcuts: Vec<QString> = entries
        .iter()
        .map(|e| QString::from(e.shortcut.as_str()))
        .collect();
    let shortcuts: QStringList = qshortcuts.iter().collect();
    qobject::spectacle_qt_popup_menu(
        owner,
        anchor as usize,
        menu_kind,
        &texts,
        &checked,
        &enabled,
        &tooltips,
        &shortcuts,
    );
}

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QObject>);
        #[rust_name = "QObjectExternal"]
        type QObject;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/core/qlist/qlist_i32.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }
    unsafe extern "C++" {
        include!("spectacle-qt/cpp/menu_shim.h");
        #[cxx_name = "spectacle_qt_popup_menu"]
        #[allow(clippy::too_many_arguments)]
        fn spectacle_qt_popup_menu(
            owner: usize,
            anchor: usize,
            kind: i32,
            texts: &QStringList,
            checked: &QList_i32,
            enabled: &QList_i32,
            tooltips: &QStringList,
            shortcuts: &QStringList,
        );
        #[cxx_name = "spectacle_qt_hide_menu"]
        fn spectacle_qt_hide_menu(owner: usize);
        include!("spectacle-qt/cpp/export_shim.h");
        #[cxx_name = "spectacle_qt_export_open_screenshots_folder"]
        fn menu_open_screenshots_folder(url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_export_image_application_names"]
        fn menu_image_application_names() -> QStringList;
        #[cxx_name = "spectacle_qt_export_purpose_available"]
        fn menu_purpose_available() -> bool;
        include!("spectacle-qt/cpp/core_factory.h");
        #[cxx_name = "spectacle_qt_export_manager_invoke_print"]
        fn export_manager_print() -> bool;
        #[cxx_name = "spectacle_qt_export_manager_invoke_open_with"]
        fn export_manager_open_with(index: i32) -> bool;
        #[cxx_name = "spectacle_qt_export_manager_invoke_open_with_dialog"]
        fn export_manager_open_with_dialog() -> bool;
        #[cxx_name = "spectacle_qt_export_manager_invoke_share"]
        fn export_manager_share() -> bool;
        #[cxx_name = "spectacle_qt_core_ocr_available"]
        fn ocr_available() -> bool;
        #[cxx_name = "spectacle_qt_core_ocr_status"]
        fn ocr_status() -> i32;
        #[cxx_name = "spectacle_qt_core_ocr_language_codes"]
        fn ocr_language_codes() -> QStringList;
        #[cxx_name = "spectacle_qt_core_ocr_language_names"]
        fn ocr_language_names() -> QStringList;
        #[cxx_name = "spectacle_qt_core_start_ocr_with_language"]
        fn start_ocr_with_language(language_code: &QString) -> bool;
        #[cxx_name = "spectacle_qt_show_preferences_dialog"]
        fn show_preferences_dialog();
        #[cxx_name = "spectacle_qt_show_help_action"]
        fn show_help_action(kind: i32);
        #[cxx_name = "spectacle_qt_settings_sync_bool"]
        fn settings_sync_bool(name: &QString, value: bool) -> bool;
        #[cxx_name = "spectacle_qt_settings_sync_double"]
        fn settings_sync_double(name: &QString, value: f64) -> bool;
        #[cxx_name = "spectacle_qt_settings_sync_int"]
        fn settings_sync_int(name: &QString, value: i32) -> bool;
        #[cxx_name = "spectacle_qt_core_take_new_screenshot"]
        fn core_take_new_screenshot();
        #[cxx_name = "spectacle_qt_core_start_recording_mode"]
        fn core_start_recording_mode(mode: i32);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, visible, READ, WRITE = write_export_visible, NOTIFY)]
        type ExportMenu = super::ExportMenuRust;

        #[qinvokable]
        #[cxx_name = "popup"]
        fn popup_export(self: Pin<&mut Self>, item: *mut QObject);

        #[qinvokable]
        #[cxx_name = "menuActionTriggered"]
        fn export_action_triggered(&self, index: i32, checked: i32);

        #[qinvokable]
        #[cxx_name = "menuClosed"]
        fn export_menu_closed(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "writeVisible"]
        fn write_export_visible(self: Pin<&mut Self>, value: bool);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, visible, READ, WRITE = write_options_visible, NOTIFY)]
        type OptionsMenu = super::OptionsMenuRust;

        #[qinvokable]
        #[cxx_name = "popup"]
        fn popup_options(self: Pin<&mut Self>, item: *mut QObject);

        #[qinvokable]
        #[cxx_name = "menuActionTriggered"]
        fn options_action_triggered(&self, index: i32, checked: i32);

        #[qinvokable]
        #[cxx_name = "delayChanged"]
        fn options_delay_changed(&self, value: f64);

        #[qinvokable]
        #[cxx_name = "menuClosed"]
        fn options_menu_closed(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "writeVisible"]
        fn write_options_visible(self: Pin<&mut Self>, value: bool);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, visible, READ, WRITE = write_help_visible, NOTIFY)]
        type HelpMenu = super::HelpMenuRust;

        #[qinvokable]
        #[cxx_name = "popup"]
        fn popup_help(self: Pin<&mut Self>, item: *mut QObject);

        #[qinvokable]
        #[cxx_name = "menuActionTriggered"]
        fn help_action_triggered(&self, index: i32, checked: i32);

        #[qinvokable]
        #[cxx_name = "menuClosed"]
        fn help_menu_closed(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "writeVisible"]
        fn write_help_visible(self: Pin<&mut Self>, value: bool);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, visible, READ, WRITE = write_screenshot_visible, NOTIFY)]
        type ScreenshotModeMenu = super::ScreenshotModeMenuRust;

        #[qinvokable]
        #[cxx_name = "popup"]
        fn popup_screenshot_modes(self: Pin<&mut Self>, item: *mut QObject);

        #[qinvokable]
        #[cxx_name = "menuActionTriggered"]
        fn screenshot_action_triggered(&self, index: i32, checked: i32);

        #[qinvokable]
        #[cxx_name = "menuClosed"]
        fn screenshot_menu_closed(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "writeVisible"]
        fn write_screenshot_visible(self: Pin<&mut Self>, value: bool);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, visible, READ, WRITE = write_recording_visible, NOTIFY)]
        type RecordingModeMenu = super::RecordingModeMenuRust;

        #[qinvokable]
        #[cxx_name = "popup"]
        fn popup_recording_modes(self: Pin<&mut Self>, item: *mut QObject);

        #[qinvokable]
        #[cxx_name = "menuActionTriggered"]
        fn recording_action_triggered(&self, index: i32, checked: i32);

        #[qinvokable]
        #[cxx_name = "menuClosed"]
        fn recording_menu_closed(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "writeVisible"]
        fn write_recording_visible(self: Pin<&mut Self>, value: bool);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, visible, READ, WRITE = write_text_visible, NOTIFY)]
        type TextContextMenu = super::TextContextMenuRust;

        #[qinvokable]
        #[cxx_name = "popup"]
        fn popup_text_context(self: Pin<&mut Self>, item: *mut QObject);

        #[qinvokable]
        #[cxx_name = "menuActionTriggered"]
        fn text_action_triggered(&self, index: i32, checked: i32);

        #[qinvokable]
        #[cxx_name = "menuClosed"]
        fn text_menu_closed(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "writeVisible"]
        fn write_text_visible(self: Pin<&mut Self>, value: bool);
    }
}

macro_rules! menu_common {
    ($closed:ident, $write:ident) => {
        pub fn $closed(mut self: Pin<&mut Self>) {
            if *self.visible() {
                self.as_mut().rust_mut().visible = false;
                self.as_mut().visible_changed();
            }
        }

        pub fn $write(mut self: Pin<&mut Self>, value: bool) {
            let owner = {
                let pinned: Pin<&mut cxx_qt::QObject> = self.as_mut().upcast_pin();
                let obj: &cxx_qt::QObject = &pinned;
                obj as *const cxx_qt::QObject as usize
            };
            if !value {
                qobject::spectacle_qt_hide_menu(owner);
            }
            if *self.visible() != value {
                self.as_mut().rust_mut().visible = value;
                self.as_mut().visible_changed();
            }
        }
    };
}

macro_rules! menu_struct {
    ($name:ident) => {
        #[allow(non_snake_case)]
        #[derive(Default)]
        pub struct $name {
            pub visible: bool,
            pending: Vec<i32>,
        }
    };
}

#[allow(non_snake_case)]
#[derive(Default)]
pub struct ExportMenuRust {
    pub visible: bool,
    pending: Vec<i32>,
    ocr_codes: Vec<String>,
}

menu_struct!(OptionsMenuRust);
menu_struct!(HelpMenuRust);
menu_struct!(ScreenshotModeMenuRust);
menu_struct!(RecordingModeMenuRust);
menu_struct!(TextContextMenuRust);

fn begin_popup<T>(
    mut self_pin: Pin<&mut T>,
    item: *mut cxx_qt::QObject,
    menu_kind: i32,
    entries: &[MenuEntry],
) -> Option<usize>
where
    T: Upcast<cxx_qt::QObject>,
{
    if item.is_null() {
        return None;
    }
    let owner = {
        let pinned: Pin<&mut cxx_qt::QObject> = self_pin.as_mut().upcast_pin();
        let obj: &cxx_qt::QObject = &pinned;
        obj as *const cxx_qt::QObject as usize
    };
    show_entries(owner, item, menu_kind, entries);
    Some(owner)
}

impl qobject::ExportMenu {
    pub fn popup_export(mut self: Pin<&mut Self>, item: *mut cxx_qt::QObject) {
        let status = spectacle_ocr::OcrStatus::from_i32(qobject::ocr_status())
            .unwrap_or(spectacle_ocr::OcrStatus::Ready);
        let codes = qobject::ocr_language_codes();
        let names = qobject::ocr_language_names();
        let mut languages = BTreeMap::new();
        for (code, name) in codes.iter().zip(names.iter()) {
            languages.insert(String::from(code), String::from(name));
        }
        let ocr_menu =
            spectacle_ocr::build_language_menu(qobject::ocr_available(), status, &languages);

        let mut entries = vec![
            action(tr("", "Open Default Screenshots Folder"), -1, true, 1),
            action(tr("@action", "Print…"), -1, true, 2),
            action(
                format!(
                    "{SUBMENU_PREFIX}{}|{}",
                    spectacle_ocr::OCR_MENU_ICON,
                    tr("@action:menu", spectacle_ocr::OCR_MENU_TITLE)
                ),
                -1,
                ocr_menu.enabled,
                0,
            ),
        ];
        let mut ocr_codes: Vec<String> = Vec::new();
        for entry in &ocr_menu.entries {
            let kind = match &entry.code {
                Some(code) => {
                    let index = ocr_codes.len();
                    ocr_codes.push(code.clone());
                    OCR_KIND_BASE + index as i32
                }
                None => 0,
            };
            entries.push(action(
                format!("{SUBITEM_PREFIX}{}", entry.text),
                -1,
                entry.enabled,
                kind,
            ));
        }
        entries.push(action(ENDSUBMENU_TEXT, -1, true, 0));
        if qobject::menu_purpose_available() {
            entries.push(action(tr("", "Share"), -1, true, 5));
        }
        entries.push(separator());
        let applications = qobject::menu_image_application_names();
        if !applications.is_empty() {
            for (index, name) in applications.iter().enumerate() {
                entries.push(action(String::from(name), -1, true, 100 + index as i32));
            }
            entries.push(separator());
        }
        entries.push(action(
            tr(
                "@action:button open screenshot in other application",
                "Other Application…",
            ),
            -1,
            true,
            3,
        ));
        if begin_popup(self.as_mut(), item, 0, &entries).is_some() {
            {
                let mut rust = self.as_mut().rust_mut();
                rust.pending = entries.iter().map(|e| e.kind).collect();
                rust.ocr_codes = ocr_codes;
            }
            if !*self.visible() {
                self.as_mut().rust_mut().visible = true;
                self.as_mut().visible_changed();
            }
        }
    }

    pub fn export_action_triggered(&self, index: i32, checked: i32) {
        let kind = self
            .pending
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(0);
        if kind >= OCR_KIND_BASE {
            let language_index = (kind - OCR_KIND_BASE) as usize;
            if let Some(code) = self.ocr_codes.get(language_index) {
                let code_q = QString::from(code.as_str());
                let started = qobject::start_ocr_with_language(&code_q);
                eprintln!("EXPORT_MENU_ACTION ocr language={code} started={started}");
            }
            return;
        }
        match kind {
            1 => {
                let url = config::load_settings().image_save.image_save_location;
                let url_q = QString::from(url.as_str());
                qobject::menu_open_screenshots_folder(&url_q);
                eprintln!("EXPORT_MENU_ACTION open_screenshots_folder url={url}");
            }
            2 => {
                let opened = qobject::export_manager_print();
                eprintln!("EXPORT_MENU_ACTION print opened={opened}");
            }
            3 => {
                let opened = qobject::export_manager_open_with_dialog();
                eprintln!("EXPORT_MENU_ACTION other application opened={opened}");
            }
            5 => {
                let opened = qobject::export_manager_share();
                eprintln!("EXPORT_MENU_ACTION share opened={opened}");
            }
            kind if kind >= 100 => {
                let index = kind - 100;
                let opened = qobject::export_manager_open_with(index);
                eprintln!("EXPORT_MENU_ACTION open_with index={index} opened={opened}");
            }
            _ => eprintln!("EXPORT_MENU_ACTION kind={kind} index={index} checked={checked}"),
        }
    }

    menu_common!(export_menu_closed, write_export_visible);
}

impl qobject::OptionsMenu {
    pub fn popup_options(mut self: Pin<&mut Self>, item: *mut cxx_qt::QObject) {
        let settings = config::load_settings();
        let has_on_click = crate::core::current_shutter_modes() & 2 != 0;
        let audio_supported = matches!(
            settings.video_save.preferred_video_format,
            spectacle_domain::VideoFormat::WebmVp9 | spectacle_domain::VideoFormat::Mp4H264
        );
        let checked = |b: bool| if b { 1 } else { 0 };
        let delay_enabled = !(has_on_click && settings.gui.capture_on_click);
        let mut entries = vec![
            section(&tr("@title:menu", "Screenshot Settings")),
            action(
                tr("@option:check for screenshots", "Include mouse pointer"),
                checked(settings.gui.include_pointer),
                true,
                1,
            )
            .tip(&tr("@info:tooltip", "Show the mouse cursor in the screenshot image")),
            action(
                tr("@option:check", "Include window titlebar and borders"),
                checked(settings.gui.include_decorations),
                true,
                2,
            )
            .tip(&tr("@info:tooltip", "Show the window title bar, the minimize/maximize/close buttons, and the window border")),
            action(
                tr("@option:check", "Include window shadow"),
                checked(settings.gui.include_shadow),
                settings.gui.include_decorations,
                3,
            )
            .tip(&tr("@info:tooltip", "Show the window shadow")),
            action(
                tr("@option:check", "Quit after manual Save or Copy"),
                checked(settings.gui.quit_after_save_copy_export),
                true,
                4,
            )
            .tip(&tr("@info:tooltip", "Quit Spectacle after manually saving or copying the image")),
        ];
        if has_on_click {
            entries.push(separator());
            entries.push(action(
                tr("@option:check", "Capture On Click"),
                checked(settings.gui.capture_on_click),
                true,
                5,
            ));
        }
        entries.push(delay_entry(settings.gui.capture_delay, delay_enabled));
        entries.push(separator());
        entries.push(section(&tr("@title:menu", "Recording Settings")));
        entries.push(
            action(
                tr("@option:check for recordings", "Include mouse pointer"),
                checked(settings.gui.video_include_pointer),
                true,
                7,
            )
            .tip(&tr(
                "@info:tooltip",
                "Show the mouse cursor in the recording",
            )),
        );
        entries.push(
            action(
                tr("@option:check for recordings", "Record system audio"),
                checked(settings.gui.video_record_system_audio),
                audio_supported,
                8,
            )
            .tip(&tr(
                "@info:tooltip",
                "Include the audio that is currently playing on the system in the recording",
            )),
        );
        entries.push(
            action(
                tr("@option:check for recordings", "Record microphone"),
                checked(settings.gui.video_record_microphone),
                audio_supported,
                9,
            )
            .tip(&tr(
                "@info:tooltip",
                "Include audio from the default microphone in the recording",
            )),
        );
        entries.push(separator());
        entries.push(action(tr("", "Configure Spectacle…"), -1, true, 10));
        entries.push(action(
            format!(
                "{SUBMENU_PREFIX}help-contents|{}",
                tr("@title:menu", "Help")
            ),
            -1,
            true,
            0,
        ));
        entries.extend(help_entries(SUBITEM_PREFIX, HELP_KIND_BASE));
        entries.push(action(ENDSUBMENU_TEXT, -1, true, 0));

        if begin_popup(self.as_mut(), item, 0, &entries).is_some() {
            self.as_mut().rust_mut().pending = entries.iter().map(|e| e.kind).collect();
            if !*self.visible() {
                self.as_mut().rust_mut().visible = true;
                self.as_mut().visible_changed();
            }
        }
    }

    pub fn options_action_triggered(&self, index: i32, checked: i32) {
        let kind = self
            .pending
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(0);
        let value = checked != 0;
        if kind == 10 {
            qobject::show_preferences_dialog();
            eprintln!("OPTIONS_MENU_ACTION configure");
            return;
        }
        if kind > HELP_KIND_BASE && kind <= HELP_KIND_BASE + 6 {
            let help_kind = kind - HELP_KIND_BASE;
            qobject::show_help_action(help_kind);
            eprintln!("OPTIONS_MENU_ACTION help kind={help_kind}");
            return;
        }
        let mut sync: Option<(&str, bool)> = None;
        config::with_store(|store| {
            let s = store.settings_mut();
            match kind {
                1 => {
                    s.gui.include_pointer = value;
                    sync = Some(("includePointer", value));
                }
                2 => {
                    s.gui.include_decorations = value;
                    sync = Some(("includeDecorations", value));
                }
                3 => {
                    s.gui.include_shadow = value;
                    sync = Some(("includeShadow", value));
                }
                4 => {
                    s.gui.quit_after_save_copy_export = value;
                    sync = Some(("quitAfterSaveCopyExport", value));
                }
                5 => {
                    s.gui.capture_on_click = value;
                    sync = Some(("captureOnClick", value));
                }
                7 => {
                    s.gui.video_include_pointer = value;
                    sync = Some(("videoIncludePointer", value));
                }
                8 => {
                    s.gui.video_record_system_audio = value;
                    sync = Some(("videoRecordSystemAudio", value));
                }
                9 => {
                    s.gui.video_record_microphone = value;
                    sync = Some(("videoRecordMicrophone", value));
                }
                _ => {}
            }
        });
        if let Some((name, value)) = sync {
            let _ = config::save();
            qobject::settings_sync_bool(&QString::from(name), value);
            eprintln!("OPTIONS_MENU_ACTION kind={kind} value={value}");
        } else if kind != 0 {
            eprintln!("OPTIONS_MENU_ACTION kind={kind} index={index} checked={checked}");
        }
    }

    pub fn options_delay_changed(&self, value: f64) {
        let clamped = if value.is_finite() {
            value.clamp(0.0, 999.0)
        } else {
            0.0
        };
        let rounded = (clamped * 10.0).round() / 10.0;
        config::with_store(|store| {
            store.settings_mut().gui.capture_delay = rounded;
        });
        let _ = config::save();
        qobject::settings_sync_double(&QString::from("captureDelay"), rounded);
        eprintln!("OPTIONS_MENU_ACTION delay value={rounded}");
    }

    menu_common!(options_menu_closed, write_options_visible);
}

impl qobject::HelpMenu {
    pub fn popup_help(mut self: Pin<&mut Self>, item: *mut cxx_qt::QObject) {
        let entries = help_entries("", 0);
        if begin_popup(self.as_mut(), item, 0, &entries).is_some() {
            self.as_mut().rust_mut().pending = entries.iter().map(|e| e.kind).collect();
            if !*self.visible() {
                self.as_mut().rust_mut().visible = true;
                self.as_mut().visible_changed();
            }
        }
    }

    pub fn help_action_triggered(&self, index: i32, checked: i32) {
        let kind = self
            .pending
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(0);
        if (1..=6).contains(&kind) {
            qobject::show_help_action(kind);
            eprintln!("HELP_MENU_ACTION kind={kind} index={index} checked={checked}");
        }
    }

    menu_common!(help_menu_closed, write_help_visible);
}

impl qobject::ScreenshotModeMenu {
    pub fn popup_screenshot_modes(mut self: Pin<&mut Self>, item: *mut cxx_qt::QObject) {
        let settings = config::load_settings();
        let current = config::capture_mode_to_i32(settings.gui.capture_mode);
        let shortcut_texts = crate::shortcuts_bridge::active_shortcut_texts();
        let entries: Vec<MenuEntry> =
            crate::capture_mode_model::build_capture_items_with_shortcuts(
                crate::core::current_grab_modes(),
                &shortcut_texts,
            )
            .iter()
            .map(|m| {
                action(
                    tr("@action in capture mode section", m.label),
                    if m.mode == current { 1 } else { 0 },
                    true,
                    m.mode,
                )
                .shortcut(&m.shortcuts)
            })
            .collect();
        if begin_popup(self.as_mut(), item, 0, &entries).is_some() {
            self.as_mut().rust_mut().pending = entries.iter().map(|e| e.kind).collect();
            if !*self.visible() {
                self.as_mut().rust_mut().visible = true;
                self.as_mut().visible_changed();
            }
        }
    }

    pub fn screenshot_action_triggered(&self, index: i32, checked: i32) {
        let mode_value = self
            .pending
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(-1);
        let _ = checked;
        if let Some(mode) = config::capture_mode_from_i32(mode_value) {
            config::with_store(|store| {
                store.settings_mut().gui.capture_mode = mode;
            });
            let _ = config::save();
            qobject::settings_sync_int(&QString::from("captureMode"), mode_value);
            qobject::core_take_new_screenshot();
            eprintln!("SCREENSHOT_MODE_MENU_ACTION takeNewScreenshot(mode={mode:?})");
        }
    }

    menu_common!(screenshot_menu_closed, write_screenshot_visible);
}

impl qobject::RecordingModeMenu {
    pub fn popup_recording_modes(mut self: Pin<&mut Self>, item: *mut cxx_qt::QObject) {
        let shortcut_texts = crate::shortcuts_bridge::active_shortcut_texts();
        let entries: Vec<MenuEntry> = crate::recording_mode_model::build_recording_items(
            crate::core::current_recording_modes(),
        )
        .iter()
        .map(|m| {
            let shortcut =
                crate::shortcuts_bridge::recording_mode_shortcut(&shortcut_texts, m.mode);
            action(tr("@item recording mode", m.label), -1, true, m.mode).shortcut(&shortcut)
        })
        .collect();
        if begin_popup(self.as_mut(), item, 0, &entries).is_some() {
            self.as_mut().rust_mut().pending = entries.iter().map(|e| e.kind).collect();
            if !*self.visible() {
                self.as_mut().rust_mut().visible = true;
                self.as_mut().visible_changed();
            }
        }
    }

    pub fn recording_action_triggered(&self, index: i32, checked: i32) {
        let mode = self
            .pending
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(-1);
        if mode >= 0 {
            qobject::core_start_recording_mode(mode);
        }
        eprintln!(
            "RECORDING_MODE_MENU_ACTION startRecording(mode={mode} index={index} checked={checked})"
        );
    }

    menu_common!(recording_menu_closed, write_recording_visible);
}

impl qobject::TextContextMenu {
    pub fn popup_text_context(mut self: Pin<&mut Self>, item: *mut cxx_qt::QObject) {
        let entries = vec![
            action(tr("", "Undo"), -1, true, 1),
            action(tr("", "Redo"), -1, true, 2),
            separator(),
            action(tr("", "Cut"), -1, true, 3),
            action(tr("", "Copy"), -1, true, 4),
            action(tr("", "Paste"), -1, true, 5),
            action(tr("", "Delete"), -1, true, 6),
            separator(),
            action(tr("", "Select All"), -1, true, 7),
        ];
        if begin_popup(self.as_mut(), item, 1, &entries).is_some() {
            self.as_mut().rust_mut().pending = entries.iter().map(|e| e.kind).collect();
            if !*self.visible() {
                self.as_mut().rust_mut().visible = true;
                self.as_mut().visible_changed();
            }
        }
    }

    pub fn text_action_triggered(&self, index: i32, checked: i32) {
        let kind = self
            .pending
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(0);
        eprintln!("TEXT_CONTEXT_MENU_ACTION kind={kind} index={index} checked={checked}");
    }

    menu_common!(text_menu_closed, write_text_visible);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_and_separator_encoding() {
        assert!(section("Menu").text.starts_with(SECTION_PREFIX));
        assert_eq!(separator().text, SEPARATOR_TEXT);
        let delay = delay_entry(1.5, false);
        assert_eq!(delay.text, format!("{DELAY_PREFIX}1.5"));
        assert_eq!(delay.kind, 6);
        assert!(!delay.enabled);
        let clamped = delay_entry(5000.0, true);
        assert_eq!(clamped.text, format!("{DELAY_PREFIX}999"));
    }

    #[test]
    fn help_entries_cover_all_actions() {
        let entries = help_entries("", 0);
        let labels: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(labels[0], "Spectacle Handbook");
        assert_eq!(labels[1], "What's This?");
        assert_eq!(labels[2], "Report Bug…");
        assert_eq!(labels[3], "Switch Application Language…");
        assert_eq!(labels[4], SEPARATOR_TEXT);
        assert_eq!(labels[5], "About Spectacle…");
        assert_eq!(labels[6], "About KDE…");
        let kinds: Vec<i32> = entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, vec![1, 2, 3, 4, 0, 5, 6]);
    }
}
