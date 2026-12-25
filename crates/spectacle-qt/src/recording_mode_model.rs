//! QML singleton `RecordingModeModel` (port of `src/RecordingModeModel.cpp`).
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QHash, QModelIndex, QString, QVariant};

pub const DISPLAY_ROLE: i32 = 0;
pub const RECORDING_MODE_ROLE: i32 = 257;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingModeItem {
    pub mode: i32,
    pub label: &'static str,
}

/// Port of `RecordingModeModel::setRecordingModes`: Region, Screen, Window.
pub fn build_recording_items(modes: i32) -> Vec<RecordingModeItem> {
    let mut items = Vec::new();
    if modes & 4 != 0 {
        items.push(RecordingModeItem {
            mode: 4,
            label: "Rectangular Region",
        });
    }
    if modes & 1 != 0 {
        items.push(RecordingModeItem {
            mode: 1,
            label: "Full Screen",
        });
    }
    if modes & 2 != 0 {
        items.push(RecordingModeItem {
            mode: 2,
            label: "Window",
        });
    }
    items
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

        include!("spectacle-qt/core_factory.h");
        #[cxx_name = "spectacle_qt_register_recording_mode_model"]
        fn register_recording_mode_model(model: usize);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, count)]
        #[base = QAbstractListModel]
        type RecordingModeModel = super::RecordingModeModelRust;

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
        #[cxx_name = "setRecordingModes"]
        fn set_recording_modes(self: Pin<&mut Self>, modes: i32);

        #[qinvokable]
        #[cxx_name = "indexOfRecordingMode"]
        fn index_of_recording_mode(&self, mode: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "displayAt"]
        fn display_at(&self, row: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "recordingModeAt"]
        fn recording_mode_at(&self, row: i32) -> i32;
    }

    impl cxx_qt::Initialize for RecordingModeModel {}
}

pub struct RecordingModeModelRust {
    pub count: i32,
    items: Vec<RecordingModeItem>,
    modes: i32,
}

impl Default for RecordingModeModelRust {
    fn default() -> Self {
        let modes = crate::core::current_recording_modes();
        let items = build_recording_items(modes);
        Self {
            count: items.len() as i32,
            items,
            modes,
        }
    }
}

impl cxx_qt::Initialize for qobject::RecordingModeModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let owner = {
            let pinned: Pin<&mut qobject::QAbstractListModel> = self.as_mut().upcast_pin();
            let obj: &qobject::QAbstractListModel = &pinned;
            obj as *const qobject::QAbstractListModel as usize
        };
        qobject::register_recording_mode_model(owner);
    }
}

impl qobject::RecordingModeModel {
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
            RECORDING_MODE_ROLE => QVariant::from(&item.mode),
            DISPLAY_ROLE => {
                let value = QString::from(item.label);
                QVariant::from(&value)
            }
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<cxx_qt_lib::QHashPair_i32_QByteArray> {
        let mut hash = QHash::<cxx_qt_lib::QHashPair_i32_QByteArray>::default();
        hash.insert(DISPLAY_ROLE, "display".into());
        hash.insert(RECORDING_MODE_ROLE, "recordingMode".into());
        hash
    }

    pub fn set_recording_modes(mut self: Pin<&mut Self>, modes: i32) {
        let items = build_recording_items(modes);
        let count = items.len() as i32;
        let old_count = self.items.len() as i32;
        self.as_mut().begin_reset_model();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.modes = modes;
            rust.items = items;
        }
        self.as_mut().end_reset_model();
        if old_count != count {
            self.as_mut().set_count(count);
        }
    }

    pub fn index_of_recording_mode(&self, mode: i32) -> i32 {
        self.items
            .iter()
            .position(|item| item.mode == mode)
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    pub fn display_at(&self, row: i32) -> QString {
        self.items
            .get(row.max(0) as usize)
            .map(|item| QString::from(item.label))
            .unwrap_or_default()
    }

    pub fn recording_mode_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|item| item.mode)
            .unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_region_screen_window() {
        let items = build_recording_items(7);
        let modes: Vec<i32> = items.iter().map(|i| i.mode).collect();
        assert_eq!(modes, vec![4, 1, 2]);
        assert_eq!(items[0].label, "Rectangular Region");
        assert_eq!(items[1].label, "Full Screen");
        assert_eq!(items[2].label, "Window");
    }

    #[test]
    fn filters_by_bitmask() {
        assert_eq!(build_recording_items(0).len(), 0);
        assert_eq!(build_recording_items(1 | 2).len(), 2);
        assert_eq!(build_recording_items(4).len(), 1);
    }
}
