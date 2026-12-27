//! QML singleton `CaptureModeModel` (port of `src/CaptureModeModel.cpp`
//! over `QAbstractListModel` via CXX-Qt).
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::collections::HashMap;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QHash, QModelIndex, QString, QVariant};

use crate::i18n::tr;

pub const DISPLAY_ROLE: i32 = 0;
pub const CAPTURE_MODE_ROLE: i32 = 257;
pub const SHORTCUTS_ROLE: i32 = 258;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureModeItem {
    pub mode: i32,
    pub label: &'static str,
    pub shortcuts: String,
}

/// Port of `CaptureModeModel::setGrabModes` com os atalhos atuais dos menus
/// (KGlobalAccel quando disponível, senão defaults do catálogo).
pub fn build_capture_items_with_shortcuts(
    modes: i32,
    shortcuts: &HashMap<spectacle_ipc::ShortcutActionId, String>,
) -> Vec<CaptureModeItem> {
    build_capture_items_with_shortcuts_for_platform(modes, shortcuts, false)
}

/// CAP-27: em Wayland o label é "Select Window"; em X11/outros,
/// "Window Under Cursor" (CaptureModeModel::captureModeLabel).
pub fn build_capture_items_with_shortcuts_for_platform(
    modes: i32,
    shortcuts: &HashMap<spectacle_ipc::ShortcutActionId, String>,
    is_wayland: bool,
) -> Vec<CaptureModeItem> {
    let has_current_screen = modes & 2 != 0;
    let shortcut = |mode: i32| crate::shortcuts_bridge::capture_mode_shortcut(shortcuts, mode);
    let mut items = Vec::new();
    if modes & 64 != 0 {
        items.push(CaptureModeItem {
            mode: 0,
            label: "Rectangular Region",
            shortcuts: shortcut(0),
        });
    }
    if modes & 1 != 0 {
        items.push(CaptureModeItem {
            mode: 1,
            label: if has_current_screen {
                "All Screens"
            } else {
                "Full Screen"
            },
            shortcuts: shortcut(1),
        });
    }
    if modes & 32 != 0 {
        items.push(CaptureModeItem {
            mode: 2,
            label: "All Screens (Scaled to same size)",
            shortcuts: shortcut(2),
        });
    }
    if has_current_screen {
        items.push(CaptureModeItem {
            mode: 3,
            label: "Current Screen",
            shortcuts: shortcut(3),
        });
    }
    if modes & 4 != 0 {
        items.push(CaptureModeItem {
            mode: 4,
            label: "Active Window",
            shortcuts: shortcut(4),
        });
    }
    if modes & 8 != 0 {
        items.push(CaptureModeItem {
            mode: 5,
            label: if is_wayland {
                "Select Window"
            } else {
                "Window Under Cursor"
            },
            shortcuts: shortcut(5),
        });
    }
    items
}

/// Defaults puros (usado por testes e por quem não quer consultar D-Bus).
pub fn build_capture_items(modes: i32) -> Vec<CaptureModeItem> {
    build_capture_items_with_shortcuts(modes, &crate::shortcuts_bridge::default_shortcut_texts())
}

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;

        include!("spectacle-qt/cpp/core_factory.h");
        #[cxx_name = "spectacle_qt_register_capture_mode_model"]
        fn register_capture_mode_model(model: usize);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, count)]
        #[base = QAbstractListModel]
        type CaptureModeModel = super::CaptureModeModelRust;

        #[cxx_override]
        #[rust_name = "row_count"]
        fn rowCount(&self, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(&self, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        #[rust_name = "role_names"]
        fn roleNames(&self) -> QHash_i32_QByteArray;

        #[inherit]
        #[rust_name = "begin_reset_model"]
        fn beginResetModel(self: Pin<&mut Self>);

        #[inherit]
        #[rust_name = "end_reset_model"]
        fn endResetModel(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "setGrabModes"]
        fn set_grab_modes(self: Pin<&mut Self>, modes: i32);

        #[qinvokable]
        #[cxx_name = "indexOfCaptureMode"]
        fn index_of_capture_mode(&self, mode: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "displayAt"]
        fn display_at(&self, row: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "captureModeAt"]
        fn capture_mode_at(&self, row: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "shortcutsAt"]
        fn shortcuts_at(&self, row: i32) -> QString;
    }

    impl cxx_qt::Initialize for CaptureModeModel {}
}

pub struct CaptureModeModelRust {
    pub count: i32,
    items: Vec<CaptureModeItem>,
    grab_modes: i32,
}

impl Default for CaptureModeModelRust {
    fn default() -> Self {
        let modes = crate::core::current_grab_modes();
        let items = build_capture_items_with_shortcuts_for_platform(
            modes,
            &crate::shortcuts_bridge::active_shortcut_texts(),
            crate::main_runtime::platform_is_wayland(),
        );
        Self {
            count: items.len() as i32,
            items,
            grab_modes: modes,
        }
    }
}

impl cxx_qt::Initialize for qobject::CaptureModeModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let owner = {
            let pinned: Pin<&mut qobject::QAbstractListModel> = self.as_mut().upcast_pin();
            let obj: &qobject::QAbstractListModel = &pinned;
            obj as *const qobject::QAbstractListModel as usize
        };
        qobject::register_capture_mode_model(owner);
    }
}

impl qobject::CaptureModeModel {
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.items.len() as i32
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if !index.is_valid() {
            return QVariant::default();
        }
        let Some(item) = self.items.get(index.row() as usize) else {
            return QVariant::default();
        };
        match role {
            CAPTURE_MODE_ROLE => QVariant::from(&item.mode),
            DISPLAY_ROLE => {
                let label = tr("@action in capture mode section", item.label);
                let value = QString::from(label.as_str());
                QVariant::from(&value)
            }
            SHORTCUTS_ROLE => {
                let value = QString::from(item.shortcuts.as_str());
                QVariant::from(&value)
            }
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<cxx_qt_lib::QHashPair_i32_QByteArray> {
        let mut hash = QHash::<cxx_qt_lib::QHashPair_i32_QByteArray>::default();
        hash.insert(DISPLAY_ROLE, "display".into());
        hash.insert(CAPTURE_MODE_ROLE, "captureMode".into());
        hash.insert(SHORTCUTS_ROLE, "shortcuts".into());
        hash
    }

    pub fn set_grab_modes(mut self: Pin<&mut Self>, modes: i32) {
        if self.as_ref().grab_modes == modes {
            return;
        }
        let items = build_capture_items_with_shortcuts(
            modes,
            &crate::shortcuts_bridge::active_shortcut_texts(),
        );
        let count = items.len() as i32;
        self.as_mut().begin_reset_model();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.grab_modes = modes;
            rust.items = items;
        }
        self.as_mut().end_reset_model();
        self.as_mut().set_count(count);
    }

    pub fn index_of_capture_mode(&self, mode: i32) -> i32 {
        self.items
            .iter()
            .position(|item| item.mode == mode)
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    pub fn display_at(&self, row: i32) -> QString {
        self.items
            .get(row.max(0) as usize)
            .map(|item| {
                let label = tr("@action in capture mode section", item.label);
                QString::from(label.as_str())
            })
            .unwrap_or_default()
    }

    pub fn capture_mode_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|item| item.mode)
            .unwrap_or(-1)
    }

    pub fn shortcuts_at(&self, row: i32) -> QString {
        self.items
            .get(row.max(0) as usize)
            .map(|item| QString::from(item.shortcuts.as_str()))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_under_cursor_label_depends_on_wayland() {
        let x11 = build_capture_items_with_shortcuts_for_platform(
            79,
            &crate::shortcuts_bridge::default_shortcut_texts(),
            false,
        );
        let item = x11.iter().find(|i| i.mode == 5).unwrap();
        assert_eq!(item.label, "Window Under Cursor");
        let wayland = build_capture_items_with_shortcuts_for_platform(
            79,
            &crate::shortcuts_bridge::default_shortcut_texts(),
            true,
        );
        let item = wayland.iter().find(|i| i.mode == 5).unwrap();
        assert_eq!(item.label, "Select Window");
    }

    #[test]
    fn default_modes_produce_expected_rows() {
        let items = build_capture_items(79);
        let m: Vec<i32> = items.iter().map(|i| i.mode).collect();
        assert_eq!(m, vec![0, 1, 3, 4, 5]);
        assert_eq!(items[1].label, "All Screens");
        assert_eq!(items[0].shortcuts, "Meta+Shift+Print");
        assert_eq!(items[1].shortcuts, "Shift+Print");
        assert_eq!(items[2].shortcuts, "");
        assert_eq!(items[3].shortcuts, "Meta+Print");
        assert_eq!(items[4].shortcuts, "Meta+Ctrl+Print");
    }

    #[test]
    fn all_screens_without_current_screen_is_full_screen() {
        let items = build_capture_items(1 | 64);
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].label, "Full Screen");
    }

    #[test]
    fn scaled_row_and_order() {
        let items = build_capture_items(1 | 2 | 4 | 8 | 32 | 64);
        let m: Vec<i32> = items.iter().map(|i| i.mode).collect();
        assert_eq!(m, vec![0, 1, 2, 3, 4, 5]);
    }
}
