//! QML singleton `VideoFormatModel` (port of `src/VideoFormatModel.cpp`).
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QHash, QModelIndex, QString, QVariant};
pub use spectacle_record::build_recording_items;
use spectacle_record::{VideoFormatItem, VideoFormats, video_format_items};

pub const DISPLAY_ROLE: i32 = 0;
pub const FORMAT_ROLE: i32 = 257;
pub const EXTENSION_ROLE: i32 = 258;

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
        #[cxx_name = "spectacle_qt_register_video_format_model"]
        fn register_video_format_model(model: usize);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, count)]
        #[base = QAbstractListModel]
        type VideoFormatModel = super::VideoFormatModelRust;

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
        #[cxx_name = "setFormats"]
        fn set_formats(self: Pin<&mut Self>, formats: i32);

        #[qinvokable]
        #[cxx_name = "indexOfFormat"]
        fn index_of_format(&self, format: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "displayAt"]
        fn display_at(&self, row: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "formatAt"]
        fn format_at(&self, row: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "extensionAt"]
        fn extension_at(&self, row: i32) -> QString;
    }

    impl cxx_qt::Initialize for VideoFormatModel {}
}

pub struct VideoFormatModelRust {
    pub count: i32,
    items: Vec<VideoFormatItem>,
    formats: i32,
}

impl Default for VideoFormatModelRust {
    fn default() -> Self {
        let formats = crate::core::current_formats();
        let items = video_format_items(VideoFormats::from_bits((formats as u32 & 0xFF) as u8));
        Self {
            count: items.len() as i32,
            items,
            formats,
        }
    }
}

impl cxx_qt::Initialize for qobject::VideoFormatModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let owner = {
            let pinned: Pin<&mut qobject::QAbstractListModel> = self.as_mut().upcast_pin();
            let obj: &qobject::QAbstractListModel = &pinned;
            obj as *const qobject::QAbstractListModel as usize
        };
        qobject::register_video_format_model(owner);
    }
}

impl qobject::VideoFormatModel {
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
            FORMAT_ROLE => QVariant::from(&item.bits),
            EXTENSION_ROLE => {
                let value = QString::from(item.extension);
                QVariant::from(&value)
            }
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
        hash.insert(FORMAT_ROLE, "format".into());
        hash.insert(EXTENSION_ROLE, "extension".into());
        hash
    }

    pub fn set_formats(mut self: Pin<&mut Self>, formats: i32) {
        let items = video_format_items(VideoFormats::from_bits((formats as u32 & 0xFF) as u8));
        let count = items.len() as i32;
        let old_count = self.items.len() as i32;
        self.as_mut().begin_reset_model();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.formats = formats;
            rust.items = items;
        }
        self.as_mut().end_reset_model();
        if old_count != count {
            self.as_mut().set_count(count);
        }
    }

    pub fn index_of_format(&self, format: i32) -> i32 {
        self.items
            .iter()
            .position(|item| item.bits == format)
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    pub fn display_at(&self, row: i32) -> QString {
        self.items
            .get(row.max(0) as usize)
            .map(|item| QString::from(item.label))
            .unwrap_or_default()
    }

    pub fn format_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|item| item.bits)
            .unwrap_or(-1)
    }

    pub fn extension_at(&self, row: i32) -> QString {
        self.items
            .get(row.max(0) as usize)
            .map(|item| QString::from(item.extension))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_video_format_model_order() {
        let items = video_format_items(VideoFormats::ALL);
        assert_eq!(
            items.iter().map(|i| i.bits).collect::<Vec<_>>(),
            vec![1, 2, 4, 8]
        );
        assert_eq!(items[0].label, "WebM/VP9");
        assert_eq!(items[1].label, "MP4/H.264");
        assert_eq!(items[2].label, "Animated WebP (better than GIF)");
        assert_eq!(items[3].label, "GIF (compatible, but inefficient)");
    }
}
