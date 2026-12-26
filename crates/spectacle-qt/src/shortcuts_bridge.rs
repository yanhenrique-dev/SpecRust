//! Atalhos globais atuais para os menus/modelos QML (MNU-09/MNU-10).
//! Lê `KGlobalAccel::read_current_shortcuts` quando há sessão D-Bus e cai nos
//! defaults do catálogo `spectacle_ipc::SHORTCUT_ACTIONS` (tests/offscreen).
#![forbid(unsafe_code)]

use std::collections::HashMap;

use spectacle_ipc::{
    KGlobalAccelClient, SHORTCUT_ACTIONS, ShortcutActionId, format_key_sequence_list,
};

pub fn default_shortcut_texts() -> HashMap<ShortcutActionId, String> {
    SHORTCUT_ACTIONS
        .iter()
        .map(|action| {
            let text = action
                .default_sequences()
                .map(|keys| format_key_sequence_list(&keys))
                .unwrap_or_default();
            (action.id, text)
        })
        .collect()
}

pub fn active_shortcut_texts() -> HashMap<ShortcutActionId, String> {
    if std::env::var_os("SPECTACLE_SHORTCUTS_DEFAULTS_ONLY").is_some()
        || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none()
    {
        return default_shortcut_texts();
    }
    let Ok(client) = KGlobalAccelClient::connect() else {
        return default_shortcut_texts();
    };
    match client.read_current_shortcuts() {
        Ok(shortcuts) => shortcuts
            .into_iter()
            .map(|(id, keys)| (id, format_key_sequence_list(&keys)))
            .collect(),
        Err(_) => default_shortcut_texts(),
    }
}

pub fn shortcut_text(
    shortcuts: &HashMap<ShortcutActionId, String>,
    id: ShortcutActionId,
) -> String {
    shortcuts.get(&id).cloned().unwrap_or_default()
}

pub fn capture_mode_shortcut(shortcuts: &HashMap<ShortcutActionId, String>, mode: i32) -> String {
    let id = match mode {
        0 => Some(ShortcutActionId::RectangularRegion),
        1 => Some(ShortcutActionId::FullScreen),
        3 => Some(ShortcutActionId::CurrentMonitor),
        4 => Some(ShortcutActionId::ActiveWindow),
        5 => Some(ShortcutActionId::WindowUnderCursor),
        _ => None,
    };
    id.map(|id| shortcut_text(shortcuts, id))
        .unwrap_or_default()
}

pub fn recording_mode_shortcut(shortcuts: &HashMap<ShortcutActionId, String>, mode: i32) -> String {
    let id = match mode {
        1 => Some(ShortcutActionId::RecordScreen),
        2 => Some(ShortcutActionId::RecordWindow),
        4 => Some(ShortcutActionId::RecordRegion),
        _ => None,
    };
    id.map(|id| shortcut_text(shortcuts, id))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcut_texts_match_catalog() {
        let shortcuts = default_shortcut_texts();
        assert_eq!(
            shortcut_text(&shortcuts, ShortcutActionId::FullScreen),
            "Shift+Print"
        );
        assert_eq!(
            shortcut_text(&shortcuts, ShortcutActionId::ActiveWindow),
            "Meta+Print"
        );
        assert_eq!(
            shortcut_text(&shortcuts, ShortcutActionId::RecordRegion),
            "Meta+Shift+R, Meta+R"
        );
        assert_eq!(
            shortcut_text(&shortcuts, ShortcutActionId::CurrentMonitor),
            ""
        );
    }

    #[test]
    fn capture_and_recording_mode_shortcuts_follow_upstream_mapping() {
        let shortcuts = default_shortcut_texts();
        assert_eq!(capture_mode_shortcut(&shortcuts, 0), "Meta+Shift+Print");
        assert_eq!(capture_mode_shortcut(&shortcuts, 1), "Shift+Print");
        assert_eq!(capture_mode_shortcut(&shortcuts, 3), "");
        assert_eq!(capture_mode_shortcut(&shortcuts, 4), "Meta+Print");
        assert_eq!(capture_mode_shortcut(&shortcuts, 5), "Meta+Ctrl+Print");
        assert_eq!(capture_mode_shortcut(&shortcuts, 2), "");
        assert_eq!(recording_mode_shortcut(&shortcuts, 1), "Meta+Alt+R");
        assert_eq!(recording_mode_shortcut(&shortcuts, 2), "Meta+Ctrl+R");
        assert_eq!(
            recording_mode_shortcut(&shortcuts, 4),
            "Meta+Shift+R, Meta+R"
        );
        assert_eq!(recording_mode_shortcut(&shortcuts, 0), "");
    }
}
