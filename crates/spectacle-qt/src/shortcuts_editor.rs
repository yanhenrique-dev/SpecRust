//! QML singleton `ShortcutsEditor` backing Preferences → Shortcuts
//! (SET-29/SET-30). State machine lives in pure `spectacle_ipc::ShortcutEditor`.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use spectacle_ipc::{
    SHORTCUT_ACTIONS, ShortcutActionId, ShortcutEditor, format_key_sequence_list,
    parse_key_sequence_list,
};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, revision, READ, NOTIFY)]
        #[qproperty(bool, modified, READ, NOTIFY)]
        type ShortcutsEditor = super::ShortcutsEditorRust;

        #[qinvokable]
        #[cxx_name = "actionCount"]
        fn action_count(&self) -> i32;

        #[qinvokable]
        #[cxx_name = "actionLabel"]
        fn action_label(&self, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "actionInternalName"]
        fn action_internal_name(&self, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "keysText"]
        fn keys_text(&self, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "savedKeysText"]
        fn saved_keys_text(&self, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "defaultKeysText"]
        fn default_keys_text(&self, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "setKeysText"]
        fn set_keys_text(self: Pin<&mut Self>, index: i32, text: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "resetChanges"]
        fn reset_changes(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "resetAction"]
        fn reset_action(self: Pin<&mut Self>, index: i32);

        #[qinvokable]
        #[cxx_name = "restoreDefaults"]
        fn restore_defaults(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "applyChanges"]
        fn apply_changes(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "hasChanges"]
        fn has_changes(&self) -> bool;

        #[qinvokable]
        #[cxx_name = "isDefault"]
        fn is_default(&self) -> bool;

        #[qinvokable]
        #[cxx_name = "actionInternalNames"]
        fn action_internal_names(&self) -> QStringList;
    }

    impl cxx_qt::Initialize for ShortcutsEditor {}
}

impl cxx_qt::Initialize for qobject::ShortcutsEditor {
    fn initialize(self: Pin<&mut Self>) {}
}

#[allow(non_snake_case)]
pub struct ShortcutsEditorRust {
    pub revision: i32,
    pub modified: bool,
    editor: ShortcutEditor,
}

impl Default for ShortcutsEditorRust {
    fn default() -> Self {
        Self {
            revision: 0,
            modified: false,
            editor: ShortcutEditor::new(),
        }
    }
}

fn action_id(index: i32) -> Option<ShortcutActionId> {
    usize::try_from(index)
        .ok()
        .and_then(|index| SHORTCUT_ACTIONS.get(index))
        .map(|action| action.id)
}

impl qobject::ShortcutsEditor {
    fn refresh(mut self: Pin<&mut Self>) {
        let modified = self.as_ref().rust().editor.is_modified();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.revision = rust.revision.wrapping_add(1);
        }
        if self.as_ref().rust().modified != modified {
            self.as_mut().rust_mut().modified = modified;
            self.as_mut().modified_changed();
        }
        self.as_mut().revision_changed();
    }

    pub fn action_count(&self) -> i32 {
        self.rust().editor.entries().len() as i32
    }

    pub fn action_label(&self, index: i32) -> QString {
        self.rust()
            .editor
            .entries()
            .get(index.max(0) as usize)
            .map(|entry| {
                QString::from(crate::i18n::tr("@action global shortcut", entry.label).as_str())
            })
            .unwrap_or_default()
    }

    pub fn action_internal_name(&self, index: i32) -> QString {
        self.rust()
            .editor
            .entries()
            .get(index.max(0) as usize)
            .map(|entry| entry.internal_name)
            .map(QString::from)
            .unwrap_or_default()
    }

    pub fn keys_text(&self, index: i32) -> QString {
        action_id(index)
            .map(|id| format_key_sequence_list(self.rust().editor.keys(id)))
            .map(|text| QString::from(text.as_str()))
            .unwrap_or_default()
    }

    pub fn saved_keys_text(&self, index: i32) -> QString {
        action_id(index)
            .map(|id| format_key_sequence_list(self.rust().editor.saved_keys(id)))
            .map(|text| QString::from(text.as_str()))
            .unwrap_or_default()
    }

    pub fn default_keys_text(&self, index: i32) -> QString {
        action_id(index)
            .map(|id| format_key_sequence_list(self.rust().editor.default_keys(id)))
            .map(|text| QString::from(text.as_str()))
            .unwrap_or_default()
    }

    pub fn set_keys_text(mut self: Pin<&mut Self>, index: i32, text: &QString) -> bool {
        let Some(id) = action_id(index) else {
            return false;
        };
        let Ok(keys) = parse_key_sequence_list(&String::from(text)) else {
            return false;
        };
        let changed = self.as_mut().rust_mut().editor.set_keys(id, keys);
        if changed {
            self.as_mut().refresh();
        }
        changed
    }

    pub fn reset_changes(mut self: Pin<&mut Self>) {
        let changed = self.as_mut().rust_mut().editor.reset_all();
        if changed {
            self.as_mut().refresh();
        }
    }

    pub fn reset_action(mut self: Pin<&mut Self>, index: i32) {
        let Some(id) = action_id(index) else {
            return;
        };
        let changed = self.as_mut().rust_mut().editor.reset_action(id);
        if changed {
            self.as_mut().refresh();
        }
    }

    pub fn restore_defaults(mut self: Pin<&mut Self>) {
        let changed = self.as_mut().rust_mut().editor.restore_defaults();
        if changed {
            self.as_mut().refresh();
        }
    }

    pub fn apply_changes(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().editor.commit();
        if changed {
            self.as_mut().refresh();
        }
        changed
    }

    pub fn has_changes(&self) -> bool {
        self.rust().editor.is_modified()
    }

    pub fn is_default(&self) -> bool {
        self.rust().editor.is_default()
    }

    pub fn action_internal_names(&self) -> QStringList {
        let values: Vec<QString> = self
            .rust()
            .editor
            .entries()
            .iter()
            .map(|entry| QString::from(entry.internal_name))
            .collect();
        values.iter().collect()
    }
}
