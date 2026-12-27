//! QML singleton `InlineMessageModel` (port of
//! `src/Gui/InlineMessageModel.cpp`). Uses model reset signals instead of
//! fine-grained insert/remove/dataChanged; replacement rules match the C++.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QHash, QModelIndex, QString, QUrl, QVariant};

pub const DISPLAY_ROLE: i32 = 0;
pub const DATA_ROLE: i32 = 257;
pub const TYPE_ROLE: i32 = 258;
pub const SUBTYPE_ROLE: i32 = 259;
pub const CONTROLS_ROLE: i32 = 260;
pub const BEHAVIORS_ROLE: i32 = 261;

pub const TYPE_INFORMATION: i32 = 0;
pub const TYPE_POSITIVE: i32 = 1;
pub const TYPE_ERROR: i32 = 2;
pub const TYPE_WARNING: i32 = 3;

pub const SUBTYPE_GENERIC: i32 = 0;

#[derive(Clone, PartialEq)]
pub struct MessageItem {
    pub text: String,
    pub data: QVariant,
    pub item_type: i32,
    pub subtype: i32,
    pub controls: i32,
    pub behaviors: i32,
}

impl PartialEq for QVariantWrapper {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

pub struct QVariantWrapper(pub QVariant);

/// Port of the predicate in `InlineMessageModel::push()`.
pub fn should_replace_existing(
    existing: &MessageItem,
    new_item: &MessageItem,
    is_information: bool,
    is_generic: bool,
) -> bool {
    let same_subtype = existing.subtype == new_item.subtype;
    (!is_generic && same_subtype)
        || (is_generic
            && is_information
            && existing.item_type == new_item.item_type
            && same_subtype)
        || (new_item.subtype != SUBTYPE_GENERIC && existing.subtype == new_item.subtype)
        || existing == new_item
}

fn messages_equal(a: &MessageItem, b: &MessageItem) -> bool {
    a.text == b.text
        && a.item_type == b.item_type
        && a.subtype == b.subtype
        && a.controls == b.controls
        && a.behaviors == b.behaviors
        && a.data == b.data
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
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;

        include!("spectacle-qt/cpp/core_factory.h");
        #[cxx_name = "spectacle_qt_register_inline_message_model"]
        fn register_inline_message_model(model: usize);
        include!("spectacle-qt/cpp/export_shim.h");
        #[cxx_name = "spectacle_qt_export_clipboard_set_content"]
        fn clipboard_set_content(content: &QVariant);
        #[cxx_name = "spectacle_qt_export_highlight_in_file_manager"]
        fn highlight_in_file_manager(url: &QString);
    }

    #[qenum(InlineMessageModel)]
    enum Type {
        Information,
        Positive,
        Error,
        Warning,
    }

    #[qenum(InlineMessageModel)]
    enum SubType {
        Generic,
        Copy,
        Save,
        Share,
        Scan,
        OCR,
    }

    #[qenum(InlineMessageModel)]
    enum Control {
        Close,
        OpenContainingFolder,
        Copy,
        ReservedBit3,
        Busy,
        ReservedBit5,
        ReservedBit6,
        ControlMask,
    }

    #[qenum(InlineMessageModel)]
    enum Behavior {
        None,
        Timeout,
        Delay,
        BehaviorMask,
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, count)]
        #[base = QAbstractListModel]
        type InlineMessageModel = super::InlineMessageModelRust;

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
        #[cxx_name = "pushMessage"]
        fn push_message(
            self: Pin<&mut Self>,
            text: &QString,
            data: &QVariant,
            messageType: i32,
            subtype: i32,
            controls: i32,
            behaviors: i32,
        );

        #[qinvokable]
        #[cxx_name = "pop"]
        fn pop(self: Pin<&mut Self>, row: i32);

        #[qinvokable]
        #[cxx_name = "clear"]
        fn clear(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "copyToClipboard"]
        fn copy_to_clipboard(&self, content: &QVariant);

        #[qinvokable]
        #[cxx_name = "openContainingFolder"]
        fn open_containing_folder(&self, url: &QUrl);

        #[qinvokable]
        #[cxx_name = "textAt"]
        fn text_at(&self, row: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "dataAt"]
        fn data_at(&self, row: i32) -> QVariant;

        #[qinvokable]
        #[cxx_name = "typeAt"]
        fn type_at(&self, row: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "subtypeAt"]
        fn subtype_at(&self, row: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "controlsAt"]
        fn controls_at(&self, row: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "behaviorsAt"]
        fn behaviors_at(&self, row: i32) -> i32;
    }

    impl cxx_qt::Initialize for InlineMessageModel {}
}

#[derive(Default)]
pub struct InlineMessageModelRust {
    pub count: i32,
    items: Vec<MessageItem>,
}

impl cxx_qt::Initialize for qobject::InlineMessageModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let owner = {
            let pinned: Pin<&mut qobject::QAbstractListModel> = self.as_mut().upcast_pin();
            let obj: &qobject::QAbstractListModel = &pinned;
            obj as *const qobject::QAbstractListModel as usize
        };
        qobject::register_inline_message_model(owner);
    }
}

impl qobject::InlineMessageModel {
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
            DISPLAY_ROLE => {
                let value = QString::from(item.text.as_str());
                QVariant::from(&value)
            }
            DATA_ROLE => item.data.clone(),
            TYPE_ROLE => QVariant::from(&item.item_type),
            SUBTYPE_ROLE => QVariant::from(&item.subtype),
            CONTROLS_ROLE => QVariant::from(&item.controls),
            BEHAVIORS_ROLE => QVariant::from(&item.behaviors),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<cxx_qt_lib::QHashPair_i32_QByteArray> {
        let mut hash = QHash::<cxx_qt_lib::QHashPair_i32_QByteArray>::default();
        hash.insert(DISPLAY_ROLE, "text".into());
        hash.insert(DATA_ROLE, "data".into());
        hash.insert(TYPE_ROLE, "type".into());
        hash.insert(SUBTYPE_ROLE, "subtype".into());
        hash.insert(CONTROLS_ROLE, "controls".into());
        hash.insert(BEHAVIORS_ROLE, "behaviors".into());
        hash
    }

    pub fn push_message(
        mut self: Pin<&mut Self>,
        text: &QString,
        data: &QVariant,
        message_type: i32,
        subtype: i32,
        controls: i32,
        behaviors: i32,
    ) {
        let item = MessageItem {
            text: String::from(text),
            data: data.clone(),
            item_type: message_type,
            subtype,
            controls,
            behaviors,
        };
        let is_information = message_type == TYPE_INFORMATION;
        let is_generic = subtype == SUBTYPE_GENERIC;
        let old_count = self.items.len() as i32;
        self.as_mut().begin_reset_model();
        let new_count;
        {
            let mut rust = self.as_mut().rust_mut();
            rust.items.retain(|existing| {
                !(should_replace_existing(existing, &item, is_information, is_generic)
                    || messages_equal(existing, &item))
            });
            rust.items.push(item);
            new_count = rust.items.len() as i32;
        }
        self.as_mut().end_reset_model();
        if old_count != new_count {
            self.as_mut().set_count(new_count);
        }
    }

    pub fn pop(mut self: Pin<&mut Self>, row: i32) {
        let len = self.items.len() as i32;
        if len == 0 {
            return;
        }
        let row = if row == -1 { len - 1 } else { row };
        if row < 0 || row >= len {
            return;
        }
        self.as_mut().begin_reset_model();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.items.remove(row as usize);
        }
        self.as_mut().end_reset_model();
        self.as_mut().set_count(len - 1);
    }

    pub fn clear(mut self: Pin<&mut Self>) {
        if self.items.is_empty() {
            return;
        }
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().items.clear();
        self.as_mut().end_reset_model();
        self.as_mut().set_count(0);
    }

    pub fn copy_to_clipboard(&self, content: &QVariant) {
        qobject::clipboard_set_content(content);
    }

    pub fn open_containing_folder(&self, url: &QUrl) {
        let text = String::from(url.to_qstring());
        qobject::highlight_in_file_manager(&QString::from(text.as_str()));
    }

    pub fn text_at(&self, row: i32) -> QString {
        self.items
            .get(row.max(0) as usize)
            .map(|item| QString::from(item.text.as_str()))
            .unwrap_or_default()
    }

    pub fn data_at(&self, row: i32) -> QVariant {
        self.items
            .get(row.max(0) as usize)
            .map(|item| item.data.clone())
            .unwrap_or_default()
    }

    pub fn type_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|i| i.item_type)
            .unwrap_or(-1)
    }

    pub fn subtype_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|i| i.subtype)
            .unwrap_or(-1)
    }

    pub fn controls_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|i| i.controls)
            .unwrap_or(-1)
    }

    pub fn behaviors_at(&self, row: i32) -> i32 {
        self.items
            .get(row.max(0) as usize)
            .map(|i| i.behaviors)
            .unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(text: &str, t: i32, s: i32) -> MessageItem {
        MessageItem {
            text: text.to_owned(),
            data: QVariant::default(),
            item_type: t,
            subtype: s,
            controls: 0,
            behaviors: 0,
        }
    }

    #[test]
    fn replacement_rules_match_cpp() {
        // Non-generic subtype replaces same subtype.
        let existing = item("a", TYPE_POSITIVE, 2);
        let new_item = item("b", TYPE_ERROR, 2);
        assert!(should_replace_existing(&existing, &new_item, false, false));
        // Generic info replaces generic info of same type.
        let existing = item("a", TYPE_INFORMATION, 0);
        let new_item = item("b", TYPE_INFORMATION, 0);
        assert!(should_replace_existing(&existing, &new_item, true, true));
        // Generic warning does not replace generic info.
        let existing = item("a", TYPE_INFORMATION, 0);
        let new_item = item("b", TYPE_WARNING, 0);
        assert!(!should_replace_existing(&existing, &new_item, false, true));
        // Exact duplicate is replaced for any subtype.
        let existing = item("same", TYPE_ERROR, 0);
        let new_item = item("same", TYPE_ERROR, 0);
        assert!(should_replace_existing(&existing, &new_item, false, true));
        // Different non-generic subtype does not replace.
        let existing = item("a", TYPE_POSITIVE, 2);
        let new_item = item("b", TYPE_POSITIVE, 3);
        assert!(!should_replace_existing(&existing, &new_item, false, false));
    }
}
