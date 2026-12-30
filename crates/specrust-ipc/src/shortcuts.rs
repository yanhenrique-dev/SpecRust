//! `ShortcutActions` catalog and `KGlobalAccel` D-Bus client/effects.
//!
//! Ports the 10 global actions of `ShortcutActions.cpp` (names, labels,
//! default shortcuts, component `org.specrust.SpecRust.desktop`) and
//! `SpectacleCore::activateAction` (including the recording toggle rule).
//!
//! The `KGlobalAccel` wire details (actionId fields, `a(ai)` key encoding,
//! flags 0/8, `doRegister` → `setShortcutKeys` → `getComponent` →
//! `setShortcutKeys(IsDefault)`) were captured from a C++ KF6 probe against a
//! fake `org.kde.kglobalaccel` service.

use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::blocking::proxy::SignalIterator;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use specrust_domain::{CaptureMode, RecordingMode};

use crate::service::IpcError;

/// KGlobalAccel component unique name (`desktopFileName() + ".desktop"`).
pub const COMPONENT_NAME: &str = "org.specrust.SpecRust.desktop";
/// KGlobalAccel component friendly name: `QCoreApplication::applicationName()`
/// (`"specrust"`), as observed on the wire from `KActionCollection`.
pub const COMPONENT_FRIENDLY_NAME: &str = "specrust";
/// KGlobalAccel component object path (`.` → `_`).
pub const COMPONENT_PATH: &str = "/component/org_specrust_SpecRust_desktop";
pub const KGLOBALACCEL_SERVICE: &str = "org.kde.kglobalaccel";
pub const KGLOBALACCEL_PATH: &str = "/kglobalaccel";
pub const KGLOBALACCEL_IFACE: &str = "org.kde.KGlobalAccel";
pub const COMPONENT_IFACE: &str = "org.kde.kglobalaccel.Component";

/// `KGlobalAccelD::SetShortcutFlag` values (shared with kf6 kglobalaccel).
pub const SHORTCUT_FLAG_SET_PRESENT: u32 = 2;
pub const SHORTCUT_FLAG_NO_AUTOLOADING: u32 = 4;
pub const SHORTCUT_FLAG_IS_DEFAULT: u32 = 8;
/// SpecRust marks all actions `isConfigurationAction=true`, so the active
/// shortcut registration omits `SetPresent` and uses `Autoloading` (flags 0).
pub const ACTIVE_SHORTCUT_FLAGS: u32 = 0;
/// Second `setShortcutKeys` call made by `setGlobalShortcut()` for defaults.
pub const DEFAULT_SHORTCUT_FLAGS: u32 = SHORTCUT_FLAG_IS_DEFAULT;

const MOD_SHIFT: i32 = 0x0200_0000;
const MOD_CTRL: i32 = 0x0400_0000;
const MOD_ALT: i32 = 0x0800_0000;
const MOD_META: i32 = 0x1000_0000;
const KEY_PRINT: i32 = 0x0100_0009;
const KEY_F1: i32 = 0x0100_0030;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeySequenceError {
    #[error("empty key sequence")]
    Empty,
    #[error("unknown key token: {0}")]
    UnknownKey(String),
}

/// Single key sequence encoded as Qt's `QKeySequence` int (`modifiers << 24 |
/// key`), matching `QKeySequence::operator int()` / the first int of the
/// `ai` wire array used by KGlobalAccel D-Bus methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeySequence(pub i32);

impl KeySequence {
    pub fn parse(text: &str) -> Result<Self, KeySequenceError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(KeySequenceError::Empty);
        }
        let mut modifiers = 0i32;
        let mut key = None;
        for token in trimmed.split('+') {
            let token = token.trim();
            if token.is_empty() {
                return Err(KeySequenceError::Empty);
            }
            match token.to_ascii_lowercase().as_str() {
                "meta" | "metamodifier" | "super" | "win" => modifiers |= MOD_META,
                "shift" | "shiftmodifier" => modifiers |= MOD_SHIFT,
                "ctrl" | "control" | "controlmodifier" => modifiers |= MOD_CTRL,
                "alt" | "altmodifier" => modifiers |= MOD_ALT,
                _ => {
                    if key.is_some() {
                        return Err(KeySequenceError::UnknownKey(token.to_string()));
                    }
                    key = Some(parse_key(token)?);
                }
            }
        }
        let key = key.ok_or(KeySequenceError::Empty)?;
        Ok(Self(modifiers | key))
    }

    pub const fn to_qt_int(self) -> i32 {
        self.0
    }

    pub const fn from_qt_int(value: i32) -> Self {
        Self(value)
    }

    /// Human-readable Qt-style key sequence (`Meta+Shift+R`, `Print`, ...).
    pub fn to_text(self) -> String {
        let mods = self.0 & 0xfe00_0000u32 as i32;
        let key = self.0 & !mods;
        let mut parts = Vec::new();
        if mods & MOD_META != 0 {
            parts.push("Meta".to_string());
        }
        if mods & MOD_CTRL != 0 {
            parts.push("Ctrl".to_string());
        }
        if mods & MOD_ALT != 0 {
            parts.push("Alt".to_string());
        }
        if mods & MOD_SHIFT != 0 {
            parts.push("Shift".to_string());
        }
        let key_name = match key {
            KEY_PRINT => "Print".to_string(),
            0x20 => "Space".to_string(),
            0x0100_0001 => "Tab".to_string(),
            0x0100_0000 => "Esc".to_string(),
            0x0100_0004 => "Return".to_string(),
            k if (0x41..=0x5a).contains(&k) => char::from_u32(k as u32).unwrap().to_string(),
            k if (0x30..=0x39).contains(&k) => char::from_u32(k as u32).unwrap().to_string(),
            k if (KEY_F1..KEY_F1 + 35).contains(&k) => format!("F{}", k - KEY_F1 + 1),
            other => format!("0x{other:x}"),
        };
        parts.push(key_name);
        parts.join("+")
    }

    /// Qt D-Bus `QKeySequence` streaming: one `ai` with 4 combined ints, the
    /// first holding the active chord and the remaining three zero.
    pub fn to_dbus_array(self) -> Vec<i32> {
        vec![self.0, 0, 0, 0]
    }

    /// Decode the first int of a Qt D-Bus `QKeySequence` `ai` array.
    pub fn from_dbus_array(values: &[i32]) -> Result<Self, KeySequenceError> {
        values
            .first()
            .copied()
            .map(Self)
            .ok_or(KeySequenceError::Empty)
    }
}

fn parse_key(token: &str) -> Result<i32, KeySequenceError> {
    let lower = token.to_ascii_lowercase();
    match lower.as_str() {
        "print" | "printscreen" => return Ok(KEY_PRINT),
        "space" => return Ok(0x20),
        "tab" => return Ok(0x0100_0001),
        "esc" | "escape" => return Ok(0x0100_0000),
        "return" | "enter" => return Ok(0x0100_0004),
        _ => {}
    }
    if lower.len() >= 2
        && lower.starts_with('f')
        && let Ok(number) = lower[1..].parse::<i32>()
        && (1..=35).contains(&number)
    {
        return Ok(KEY_F1 + (number - 1));
    }
    let mut chars = token.chars();
    if let (Some(ch), None) = (chars.next(), chars.next())
        && ch.is_ascii_alphanumeric()
    {
        return Ok(ch.to_ascii_uppercase() as i32);
    }
    Err(KeySequenceError::UnknownKey(token.to_string()))
}

/// Parse a comma-separated list of shortcuts (empty list allowed).
pub fn parse_key_sequence_list(text: &str) -> Result<Vec<KeySequence>, KeySequenceError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    trimmed
        .split(',')
        .map(|part| KeySequence::parse(part.trim()))
        .collect()
}

pub fn format_key_sequence_list(keys: &[KeySequence]) -> String {
    keys.iter()
        .map(|key| key.to_text())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutEditorEntry {
    pub id: ShortcutActionId,
    pub internal_name: &'static str,
    pub label: &'static str,
    pub wayland_label: Option<&'static str>,
    pub default_keys: Vec<KeySequence>,
}

/// Pending/saved/default shortcut state backing the Preferences Shortcuts
/// page (SET-29/SET-30): edits stay pending until committed; Reset/Cancel
/// restores saved values; Defaults restores `ShortcutActions` defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutEditor {
    entries: Vec<ShortcutEditorEntry>,
    saved: Vec<Vec<KeySequence>>,
    pending: Vec<Vec<KeySequence>>,
    defaults: Vec<Vec<KeySequence>>,
}

impl Default for ShortcutEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl ShortcutEditor {
    pub fn new() -> Self {
        let entries: Vec<ShortcutEditorEntry> = SHORTCUT_ACTIONS
            .iter()
            .map(|action| ShortcutEditorEntry {
                id: action.id,
                internal_name: action.internal_name,
                label: action.label,
                wayland_label: action.wayland_label,
                default_keys: action
                    .default_sequences()
                    .expect("catalog default keys are valid"),
            })
            .collect();
        let defaults: Vec<Vec<KeySequence>> = entries
            .iter()
            .map(|entry| entry.default_keys.clone())
            .collect();
        Self {
            entries,
            saved: defaults.clone(),
            pending: defaults.clone(),
            defaults,
        }
    }

    pub fn with_saved(saved: &[(ShortcutActionId, Vec<KeySequence>)]) -> Self {
        let mut editor = Self::new();
        for (id, keys) in saved {
            if let Some(index) = editor.index_of(*id) {
                editor.saved[index] = keys.clone();
                editor.pending[index] = keys.clone();
            }
        }
        editor
    }

    pub fn entries(&self) -> &[ShortcutEditorEntry] {
        &self.entries
    }

    pub fn index_of(&self, id: ShortcutActionId) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub fn keys(&self, id: ShortcutActionId) -> &[KeySequence] {
        self.index_of(id)
            .map(|index| self.pending[index].as_slice())
            .unwrap_or(&[])
    }

    pub fn saved_keys(&self, id: ShortcutActionId) -> &[KeySequence] {
        self.index_of(id)
            .map(|index| self.saved[index].as_slice())
            .unwrap_or(&[])
    }

    pub fn default_keys(&self, id: ShortcutActionId) -> &[KeySequence] {
        self.index_of(id)
            .map(|index| self.defaults[index].as_slice())
            .unwrap_or(&[])
    }

    pub fn set_keys(&mut self, id: ShortcutActionId, keys: Vec<KeySequence>) -> bool {
        let Some(index) = self.index_of(id) else {
            return false;
        };
        if self.pending[index] == keys {
            return false;
        }
        self.pending[index] = keys;
        true
    }

    /// Cancel/Revert unsaved edits.
    pub fn reset_all(&mut self) -> bool {
        if self.pending == self.saved {
            return false;
        }
        self.pending = self.saved.clone();
        true
    }

    pub fn reset_action(&mut self, id: ShortcutActionId) -> bool {
        let Some(index) = self.index_of(id) else {
            return false;
        };
        if self.pending[index] == self.saved[index] {
            return false;
        }
        self.pending[index] = self.saved[index].clone();
        true
    }

    /// "Defaults": pending becomes the catalog defaults.
    pub fn restore_defaults(&mut self) -> bool {
        if self.pending == self.defaults {
            return false;
        }
        self.pending = self.defaults.clone();
        true
    }

    pub fn is_modified(&self) -> bool {
        self.pending != self.saved
    }

    pub fn is_default(&self) -> bool {
        self.pending == self.defaults
    }

    /// Apply: saved becomes pending; returns false if nothing changed.
    pub fn commit(&mut self) -> bool {
        if !self.is_modified() {
            return false;
        }
        self.saved = self.pending.clone();
        true
    }

    pub fn saved_changes(&self) -> Vec<(ShortcutActionId, Vec<KeySequence>)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(index, _)| self.pending[*index] != self.saved[*index])
            .map(|(index, entry)| (entry.id, self.pending[index].clone()))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutActionId {
    Launch,
    FullScreen,
    CurrentMonitor,
    ActiveWindow,
    RectangularRegion,
    WindowUnderCursor,
    RecordScreen,
    RecordWindow,
    RecordRegion,
    OpenWithoutScreenshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutAction {
    pub id: ShortcutActionId,
    /// Internal `QAction::objectName()` / KGlobalAccel action unique name.
    pub internal_name: &'static str,
    pub label: &'static str,
    /// `WindowUnderCursorScreenShot` says "Capture Selected Window" on
    /// Wayland and "Capture Window Under Cursor" on X11.
    pub wayland_label: Option<&'static str>,
    pub default_keys: &'static [&'static str],
    /// Matching `[Desktop Action <name>]` (None for `_launch`).
    pub desktop_action: Option<&'static str>,
}

impl ShortcutAction {
    pub fn label_for(self, is_wayland: bool) -> &'static str {
        if is_wayland {
            self.wayland_label.unwrap_or(self.label)
        } else {
            self.label
        }
    }

    pub fn default_sequences(self) -> Result<Vec<KeySequence>, KeySequenceError> {
        self.default_keys
            .iter()
            .map(|text| KeySequence::parse(text))
            .collect()
    }
}

/// The 10 global actions in `ShortcutActions` constructor order.
pub const SHORTCUT_ACTIONS: [ShortcutAction; 10] = [
    ShortcutAction {
        id: ShortcutActionId::Launch,
        internal_name: "_launch",
        label: "Launch SpecRust",
        wayland_label: None,
        default_keys: &["Print", "Meta+Shift+S"],
        desktop_action: None,
    },
    ShortcutAction {
        id: ShortcutActionId::FullScreen,
        internal_name: "FullScreenScreenShot",
        label: "Capture Entire Desktop",
        wayland_label: None,
        default_keys: &["Shift+Print"],
        desktop_action: Some("FullScreenScreenShot"),
    },
    ShortcutAction {
        id: ShortcutActionId::CurrentMonitor,
        internal_name: "CurrentMonitorScreenShot",
        label: "Capture Current Monitor",
        wayland_label: None,
        default_keys: &[],
        desktop_action: Some("CurrentMonitorScreenShot"),
    },
    ShortcutAction {
        id: ShortcutActionId::ActiveWindow,
        internal_name: "ActiveWindowScreenShot",
        label: "Capture Active Window",
        wayland_label: None,
        default_keys: &["Meta+Print"],
        desktop_action: Some("ActiveWindowScreenShot"),
    },
    ShortcutAction {
        id: ShortcutActionId::RectangularRegion,
        internal_name: "RectangularRegionScreenShot",
        label: "Capture Rectangular Region",
        wayland_label: None,
        default_keys: &["Meta+Shift+Print"],
        desktop_action: Some("RectangularRegionScreenShot"),
    },
    ShortcutAction {
        id: ShortcutActionId::WindowUnderCursor,
        internal_name: "WindowUnderCursorScreenShot",
        label: "Capture Window Under Cursor",
        wayland_label: Some("Capture Selected Window"),
        default_keys: &["Meta+Ctrl+Print"],
        desktop_action: Some("WindowUnderCursorScreenShot"),
    },
    ShortcutAction {
        id: ShortcutActionId::RecordScreen,
        internal_name: "RecordScreen",
        label: "Start/Stop Screen Recording",
        wayland_label: None,
        default_keys: &["Meta+Alt+R"],
        desktop_action: Some("RecordScreen"),
    },
    ShortcutAction {
        id: ShortcutActionId::RecordWindow,
        internal_name: "RecordWindow",
        label: "Start/Stop Window Recording",
        wayland_label: None,
        default_keys: &["Meta+Ctrl+R"],
        desktop_action: Some("RecordWindow"),
    },
    ShortcutAction {
        id: ShortcutActionId::RecordRegion,
        internal_name: "RecordRegion",
        label: "Start/Stop Region Recording",
        wayland_label: None,
        default_keys: &["Meta+Shift+R", "Meta+R"],
        desktop_action: Some("RecordRegion"),
    },
    ShortcutAction {
        id: ShortcutActionId::OpenWithoutScreenshot,
        internal_name: "OpenWithoutScreenshot",
        label: "Launch SpecRust without capturing",
        wayland_label: None,
        default_keys: &[],
        desktop_action: Some("OpenWithoutScreenshot"),
    },
];

pub fn action_by_id(id: ShortcutActionId) -> &'static ShortcutAction {
    SHORTCUT_ACTIONS
        .iter()
        .find(|action| action.id == id)
        .expect("all ShortcutActionId variants are in SHORTCUT_ACTIONS")
}

pub fn action_by_name(internal_name: &str) -> Option<&'static ShortcutAction> {
    SHORTCUT_ACTIONS
        .iter()
        .find(|action| action.internal_name == internal_name)
}

/// KGlobalAccel `actionId` (`as`): component unique, action unique,
/// component friendly, action friendly (`KGlobalAccel::actionIdFields`).
pub fn action_id_for(id: ShortcutActionId, is_wayland: bool) -> Vec<String> {
    let action = action_by_id(id);
    vec![
        COMPONENT_NAME.to_string(),
        action.internal_name.to_string(),
        COMPONENT_FRIENDLY_NAME.to_string(),
        action.label_for(is_wayland).to_string(),
    ]
}

/// X11-labelled actionId (see [`action_id_for`] for the dynamic label).
pub fn action_id(id: ShortcutActionId) -> Vec<String> {
    action_id_for(id, false)
}

/// Effect of a global-shortcut activation (`SpectacleCore::activateAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutEffect {
    FinishRecording,
    Capture(CaptureMode),
    Record(RecordingMode),
    OpenWithoutScreenshot,
    None,
}

/// Port of `SpectacleCore::activateAction`: if recording, ANY action finishes
/// the recording (known upstream limitation); otherwise maps the action name.
pub fn effect_for_action_name(
    action_name: &str,
    is_recording: bool,
    _current_recording_mode: Option<RecordingMode>,
) -> ShortcutEffect {
    if is_recording {
        return ShortcutEffect::FinishRecording;
    }
    match action_name {
        "FullScreenScreenShot" => ShortcutEffect::Capture(CaptureMode::AllScreens),
        "CurrentMonitorScreenShot" => ShortcutEffect::Capture(CaptureMode::CurrentScreen),
        "ActiveWindowScreenShot" => ShortcutEffect::Capture(CaptureMode::ActiveWindow),
        "WindowUnderCursorScreenShot" => ShortcutEffect::Capture(CaptureMode::WindowUnderCursor),
        "RectangularRegionScreenShot" => ShortcutEffect::Capture(CaptureMode::RectangularRegion),
        "RecordRegion" => ShortcutEffect::Record(RecordingMode::Region),
        "RecordScreen" => ShortcutEffect::Record(RecordingMode::Screen),
        "RecordWindow" => ShortcutEffect::Record(RecordingMode::Window),
        "OpenWithoutScreenshot" => ShortcutEffect::OpenWithoutScreenshot,
        // C++ activateAction has no branch for `_launch` (or unknown names);
        // `_launch` is handled by kglobalacceld via X-KDE-Shortcuts/desktop.
        _ => ShortcutEffect::None,
    }
}

pub fn effect_for_action(action: ShortcutActionId, is_recording: bool) -> ShortcutEffect {
    effect_for_action_name(action_by_id(action).internal_name, is_recording, None)
}

/// Payload of `org.kde.kglobalaccel.Component.pressed`.
#[derive(Debug, Clone, PartialEq)]
pub struct PressedShortcut {
    pub action_id: String,
    pub options: HashMap<String, OwnedValue>,
}

/// Parse a `pressed` signal message from the component object.
pub fn parse_pressed_signal(message: &zbus::Message) -> Result<PressedShortcut, IpcError> {
    let (action_id, options): (String, HashMap<String, OwnedValue>) = message
        .body()
        .deserialize()
        .map_err(|error| IpcError::Reply(error.to_string()))?;
    Ok(PressedShortcut { action_id, options })
}

/// Blocking zbus client for `org.kde.kglobalaccel` and its component object.
pub struct KGlobalAccelClient {
    connection: Connection,
    service: String,
    component: String,
    wayland: bool,
}

impl KGlobalAccelClient {
    pub fn connect() -> Result<Self, IpcError> {
        Ok(Self::with_connection(Connection::session()?))
    }

    pub fn with_connection(connection: Connection) -> Self {
        Self {
            connection,
            service: KGLOBALACCEL_SERVICE.to_string(),
            component: COMPONENT_NAME.to_string(),
            wayland: false,
        }
    }

    pub fn with_wayland(mut self, wayland: bool) -> Self {
        self.wayland = wayland;
        self
    }

    pub fn set_wayland(&mut self, wayland: bool) {
        self.wayland = wayland;
    }

    pub fn is_wayland(&self) -> bool {
        self.wayland
    }

    pub fn component_name(&self) -> &str {
        &self.component
    }

    pub fn component_path(&self) -> String {
        format!("/component/{}", self.component.replace('.', "_"))
    }

    pub fn action_id(&self, action: ShortcutActionId) -> Vec<String> {
        action_id_for(action, self.wayland)
    }

    /// `/kglobalaccel` `org.kde.KGlobalAccel.doRegister(actionId)`.
    pub fn do_register_with_id(&self, action_id: &[String]) -> Result<(), IpcError> {
        self.connection.call_method(
            Some(self.service.as_str()),
            KGLOBALACCEL_PATH,
            Some(KGLOBALACCEL_IFACE),
            "doRegister",
            &(action_id.to_vec(),),
        )?;
        Ok(())
    }

    pub fn do_register(&self, action: ShortcutActionId) -> Result<(), IpcError> {
        self.do_register_with_id(&self.action_id(action))
    }

    /// `/kglobalaccel` `org.kde.KGlobalAccel.getComponent(componentUnique)`.
    pub fn get_component(&self) -> Result<String, IpcError> {
        let reply = self.connection.call_method(
            Some(self.service.as_str()),
            KGLOBALACCEL_PATH,
            Some(KGLOBALACCEL_IFACE),
            "getComponent",
            &(self.component.clone(),),
        )?;
        let (path,): (OwnedObjectPath,) = reply
            .body()
            .deserialize()
            .map_err(|error| IpcError::Reply(error.to_string()))?;
        Ok(path.to_string())
    }

    /// Wire form of `setShortcutKeys`: keys are `a(ai)` arrays of 4 ints.
    pub fn set_shortcut_keys_wire(
        &self,
        action_id: &[String],
        keys: &[(Vec<i32>,)],
        flags: u32,
    ) -> Result<Vec<(Vec<i32>,)>, IpcError> {
        let reply = self.connection.call_method(
            Some(self.service.as_str()),
            KGLOBALACCEL_PATH,
            Some(KGLOBALACCEL_IFACE),
            "setShortcutKeys",
            &(action_id.to_vec(), keys.to_vec(), flags),
        )?;
        let (stored,): (Vec<(Vec<i32>,)>,) = reply
            .body()
            .deserialize()
            .map_err(|error| IpcError::Reply(error.to_string()))?;
        Ok(stored)
    }

    fn encode_keys(keys: &[KeySequence]) -> Vec<(Vec<i32>,)> {
        keys.iter().map(|key| (key.to_dbus_array(),)).collect()
    }

    fn decode_keys(wire: &[(Vec<i32>,)]) -> Result<Vec<KeySequence>, IpcError> {
        wire.iter()
            .map(|(values,)| {
                KeySequence::from_dbus_array(values)
                    .map_err(|error| IpcError::Reply(error.to_string()))
            })
            .collect()
    }

    /// `setShortcutKeys` for one of the 10 actions (`flags` are the
    /// KGlobalAccel flag bits: 0 active, 8 default, etc).
    pub fn set_shortcut_keys_with_id(
        &self,
        action_id: &[String],
        keys: &[KeySequence],
        flags: u32,
    ) -> Result<Vec<KeySequence>, IpcError> {
        let stored = self.set_shortcut_keys_wire(action_id, &Self::encode_keys(keys), flags)?;
        Self::decode_keys(&stored)
    }

    pub fn set_shortcut_keys(
        &self,
        action: ShortcutActionId,
        keys: &[KeySequence],
        flags: u32,
    ) -> Result<Vec<KeySequence>, IpcError> {
        self.set_shortcut_keys_with_id(&self.action_id(action), keys, flags)
    }

    fn shortcut_keys_wire(
        &self,
        method: &str,
        action_id: &[String],
    ) -> Result<Vec<(Vec<i32>,)>, IpcError> {
        let reply = self.connection.call_method(
            Some(self.service.as_str()),
            KGLOBALACCEL_PATH,
            Some(KGLOBALACCEL_IFACE),
            method,
            &(action_id.to_vec(),),
        )?;
        let (keys,): (Vec<(Vec<i32>,)>,) = reply
            .body()
            .deserialize()
            .map_err(|error| IpcError::Reply(error.to_string()))?;
        Ok(keys)
    }

    /// Current shortcut keys (`KGlobalAccel.shortcutKeys`).
    pub fn read_shortcut_keys_with_id(
        &self,
        action_id: &[String],
    ) -> Result<Vec<KeySequence>, IpcError> {
        let wire = self.shortcut_keys_wire("shortcutKeys", action_id)?;
        Self::decode_keys(&wire)
    }

    pub fn read_shortcut_keys(
        &self,
        action: ShortcutActionId,
    ) -> Result<Vec<KeySequence>, IpcError> {
        self.read_shortcut_keys_with_id(&self.action_id(action))
    }

    /// Default shortcut keys (`KGlobalAccel.defaultShortcutKeys`).
    pub fn read_default_shortcut_keys(
        &self,
        action: ShortcutActionId,
    ) -> Result<Vec<KeySequence>, IpcError> {
        let wire = self.shortcut_keys_wire("defaultShortcutKeys", &self.action_id(action))?;
        Self::decode_keys(&wire)
    }

    pub fn read_current_shortcuts(
        &self,
    ) -> Result<Vec<(ShortcutActionId, Vec<KeySequence>)>, IpcError> {
        SHORTCUT_ACTIONS
            .iter()
            .map(|action| {
                self.read_shortcut_keys(action.id)
                    .map(|keys| (action.id, keys))
            })
            .collect()
    }

    /// `org.kde.kglobalaccel.Component.shortcutNames` (no context overload).
    pub fn shortcut_names(&self) -> Result<Vec<String>, IpcError> {
        let reply = self.connection.call_method(
            Some(self.service.as_str()),
            self.component_path(),
            Some(COMPONENT_IFACE),
            "shortcutNames",
            &(),
        )?;
        let (names,): (Vec<String>,) = reply
            .body()
            .deserialize()
            .map_err(|error| IpcError::Reply(error.to_string()))?;
        Ok(names)
    }

    /// `org.kde.kglobalaccel.Component.invokeShortcut(actionName)`.
    pub fn invoke_shortcut(&self, action_name: &str) -> Result<(), IpcError> {
        self.connection.call_method(
            Some(self.service.as_str()),
            self.component_path(),
            Some(COMPONENT_IFACE),
            "invokeShortcut",
            &(action_name.to_string(),),
        )?;
        Ok(())
    }

    /// Subscribe to `org.kde.kglobalaccel.Component.pressed` signals.
    pub fn pressed_iterator(&self) -> Result<SignalIterator<'static>, IpcError> {
        let proxy = zbus::blocking::Proxy::new(
            &self.connection,
            self.service.clone(),
            self.component_path(),
            COMPONENT_IFACE,
        )?;
        Ok(proxy.receive_signal("pressed")?)
    }

    /// Reset explícito e opt-in (usado apenas por probes/oracle): grava os
    /// padrões como atalho ativo (flags 0), sobrescrevendo customizações do
    /// usuário. **Não** chamar no startup nem em invocações de background;
    /// para o startup use [`Self::register_missing_defaults`].
    pub fn register_defaults(&self) -> Result<Vec<ShortcutActionId>, IpcError> {
        let mut registered = Vec::new();
        for action in &SHORTCUT_ACTIONS {
            let id = self.action_id(action.id);
            self.do_register_with_id(&id)?;
            let defaults = action
                .default_sequences()
                .map_err(|error| IpcError::Reply(error.to_string()))?;
            self.set_shortcut_keys_with_id(&id, &defaults, ACTIVE_SHORTCUT_FLAGS)?;
            self.get_component()?;
            self.set_shortcut_keys_with_id(&id, &defaults, DEFAULT_SHORTCUT_FLAGS)?;
            registered.push(action.id);
        }
        Ok(registered)
    }

    /// Registra os 10 actions sem sobrescrever atalhos já ativos: só aplica os
    /// padrões (flags 0 e 8) quando a ação não tem sequência ativa. Usado tanto
    /// na instalação quanto na inicialização do serviço D-Bus.
    pub fn register_missing_defaults(&self) -> Result<Vec<ShortcutActionId>, IpcError> {
        register_missing_defaults_with(
            &SHORTCUT_ACTIONS,
            |id| action_id_for(id, self.wayland),
            |action_id| self.do_register_with_id(action_id),
            |action_id| self.read_shortcut_keys_with_id(action_id),
            |action_id, keys, flags| {
                self.set_shortcut_keys_with_id(action_id, keys, flags)
                    .map(|_| ())
            },
            || self.get_component().map(|_| ()),
        )
    }
}

/// Aplica defaults apenas nas ações sem sequência ativa (testável com um
/// estado falso do KGlobalAccel, sem depender de D-Bus do sistema).
pub fn register_missing_defaults_with<FId, FReg, FRead, FSet, FComp>(
    actions: &[ShortcutAction],
    id_for: FId,
    mut do_register: FReg,
    read_active: FRead,
    mut set_keys: FSet,
    mut get_component: FComp,
) -> Result<Vec<ShortcutActionId>, IpcError>
where
    FId: Fn(ShortcutActionId) -> Vec<String>,
    FReg: FnMut(&[String]) -> Result<(), IpcError>,
    FRead: Fn(&[String]) -> Result<Vec<KeySequence>, IpcError>,
    FSet: FnMut(&[String], &[KeySequence], u32) -> Result<(), IpcError>,
    FComp: FnMut() -> Result<(), IpcError>,
{
    let mut applied = Vec::new();
    for action in actions {
        let id = id_for(action.id);
        do_register(&id)?;
        if !read_active(&id)?.is_empty() {
            // Já existe atalho (padrão ou customização do usuário): preservar.
            continue;
        }
        let defaults = action
            .default_sequences()
            .map_err(|error| IpcError::Reply(error.to_string()))?;
        if defaults.is_empty() {
            // Ação sem atalho padrão: nada a aplicar (não inventa atalho).
            continue;
        }
        set_keys(&id, &defaults, ACTIVE_SHORTCUT_FLAGS)?;
        get_component()?;
        set_keys(&id, &defaults, DEFAULT_SHORTCUT_FLAGS)?;
        applied.push(action.id);
    }
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn catalog_has_10_actions_in_upstream_order_with_internal_names() {
        let names: Vec<&str> = SHORTCUT_ACTIONS
            .iter()
            .map(|action| action.internal_name)
            .collect();
        assert_eq!(
            names,
            vec![
                "_launch",
                "FullScreenScreenShot",
                "CurrentMonitorScreenShot",
                "ActiveWindowScreenShot",
                "RectangularRegionScreenShot",
                "WindowUnderCursorScreenShot",
                "RecordScreen",
                "RecordWindow",
                "RecordRegion",
                "OpenWithoutScreenshot",
            ]
        );
    }

    #[test]
    fn catalog_names_match_installed_kglobalaccel_fixture() {
        let fixture = include_str!("../../../fixtures/dbus/kglobalaccel-shortcut-names.txt");
        let installed: BTreeSet<&str> = fixture
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let catalog: BTreeSet<&str> = SHORTCUT_ACTIONS
            .iter()
            .map(|action| action.internal_name)
            .collect();
        assert_eq!(installed, catalog);
    }

    #[test]
    fn component_name_and_path_match_upstream() {
        assert_eq!(COMPONENT_NAME, "org.specrust.SpecRust.desktop");
        assert_eq!(COMPONENT_PATH, "/component/org_specrust_SpecRust_desktop");
        assert_eq!(
            COMPONENT_NAME.replace('.', "_"),
            "org_specrust_SpecRust_desktop"
        );
        assert_eq!(COMPONENT_FRIENDLY_NAME, "specrust");
    }

    #[test]
    fn default_keys_match_matrix_and_parse_to_qt_ints() {
        let expected: &[(ShortcutActionId, &[&str])] = &[
            (ShortcutActionId::Launch, &["Print", "Meta+Shift+S"]),
            (ShortcutActionId::FullScreen, &["Shift+Print"]),
            (ShortcutActionId::CurrentMonitor, &[]),
            (ShortcutActionId::ActiveWindow, &["Meta+Print"]),
            (ShortcutActionId::RectangularRegion, &["Meta+Shift+Print"]),
            (ShortcutActionId::WindowUnderCursor, &["Meta+Ctrl+Print"]),
            (ShortcutActionId::RecordScreen, &["Meta+Alt+R"]),
            (ShortcutActionId::RecordWindow, &["Meta+Ctrl+R"]),
            (ShortcutActionId::RecordRegion, &["Meta+Shift+R", "Meta+R"]),
            (ShortcutActionId::OpenWithoutScreenshot, &[]),
        ];
        assert_eq!(SHORTCUT_ACTIONS.len(), expected.len());
        for (action, (id, keys)) in SHORTCUT_ACTIONS.iter().zip(expected) {
            assert_eq!(action.id, *id);
            assert_eq!(action.default_keys, *keys);
            let parsed = action.default_sequences().unwrap();
            assert_eq!(parsed.len(), keys.len());
        }
        assert_eq!(
            KeySequence::parse("Print").unwrap().to_qt_int(),
            0x0100_0009
        );
        assert_eq!(
            KeySequence::parse("Meta+Shift+S").unwrap().to_qt_int(),
            0x1000_0000 | 0x0200_0000 | 0x53
        );
        assert_eq!(
            KeySequence::parse("Meta+Ctrl+Print").unwrap().to_qt_int(),
            0x1000_0000 | 0x0400_0000 | 0x0100_0009
        );
        assert_eq!(
            KeySequence::parse("Meta+Alt+R").unwrap().to_qt_int(),
            0x1000_0000 | 0x0800_0000 | 0x52
        );
    }

    #[test]
    fn key_sequences_use_qt_four_int_dbus_wire_format() {
        // Captured from the C++ KF6 oracle: Meta+Shift+R = 301989970,
        // Meta+R = 268435538, each streamed as (ai) with 4 ints.
        let shift_r = KeySequence::parse("Meta+Shift+R").unwrap();
        let meta_r = KeySequence::parse("Meta+R").unwrap();
        assert_eq!(shift_r.to_qt_int(), 301_989_970);
        assert_eq!(meta_r.to_qt_int(), 268_435_538);
        assert_eq!(shift_r.to_dbus_array(), vec![301_989_970, 0, 0, 0]);
        assert_eq!(meta_r.to_dbus_array(), vec![268_435_538, 0, 0, 0]);
        assert_eq!(
            KeySequence::from_dbus_array(&[301_989_970, 0, 0, 0]).unwrap(),
            shift_r
        );
        assert_eq!(
            KeySequence::from_dbus_array(&[]),
            Err(KeySequenceError::Empty)
        );
    }

    #[test]
    fn key_sequence_rejects_invalid_tokens() {
        assert_eq!(KeySequence::parse(""), Err(KeySequenceError::Empty));
        assert!(matches!(
            KeySequence::parse("Meta+Nope"),
            Err(KeySequenceError::UnknownKey(_))
        ));
        assert!(matches!(
            KeySequence::parse("Meta+Shift"),
            Err(KeySequenceError::Empty)
        ));
    }

    #[test]
    fn labels_differ_for_window_under_cursor_on_wayland() {
        let action = action_by_id(ShortcutActionId::WindowUnderCursor);
        assert_eq!(action.label_for(false), "Capture Window Under Cursor");
        assert_eq!(action.label_for(true), "Capture Selected Window");
        assert_eq!(
            action_by_id(ShortcutActionId::FullScreen).label_for(true),
            "Capture Entire Desktop"
        );
        assert_eq!(
            action_id_for(ShortcutActionId::WindowUnderCursor, false)[3],
            "Capture Window Under Cursor"
        );
        assert_eq!(
            action_id_for(ShortcutActionId::WindowUnderCursor, true)[3],
            "Capture Selected Window"
        );
    }

    #[test]
    fn action_id_matches_cpp_kglobalaccel_oracle() {
        // C++ KF6 probe with KActionCollection component
        // "org.specrust.SpecRust.desktop" and QAction text:
        // ["org.specrust.SpecRust.desktop", "RecordRegion", "specrust",
        //  "Start/Stop Region Recording"].
        let id = action_id(ShortcutActionId::RecordRegion);
        assert_eq!(id[0], "org.specrust.SpecRust.desktop");
        assert_eq!(id[1], "RecordRegion");
        assert_eq!(id[2], "specrust");
        assert_eq!(id[3], "Start/Stop Region Recording");
        assert_eq!(id.len(), 4);
    }

    #[test]
    fn shortcut_flags_match_kglobalacceld_enum() {
        assert_eq!(SHORTCUT_FLAG_SET_PRESENT, 2);
        assert_eq!(SHORTCUT_FLAG_NO_AUTOLOADING, 4);
        assert_eq!(SHORTCUT_FLAG_IS_DEFAULT, 8);
        assert_eq!(ACTIVE_SHORTCUT_FLAGS, 0);
        assert_eq!(DEFAULT_SHORTCUT_FLAGS, 8);
    }

    #[test]
    fn desktop_actions_match_shortcut_internal_names() {
        let shortcut_names: BTreeSet<&str> = SHORTCUT_ACTIONS
            .iter()
            .map(|action| action.internal_name)
            .collect();
        let desktop_actions: Vec<&str> = SHORTCUT_ACTIONS
            .iter()
            .filter_map(|action| action.desktop_action)
            .collect();
        assert_eq!(desktop_actions.len(), 9);
        for action in desktop_actions {
            assert!(shortcut_names.contains(action));
        }
    }

    #[test]
    fn shortcut_editor_edit_cancel_defaults_and_apply() {
        let mut editor = ShortcutEditor::new();
        assert_eq!(editor.entries().len(), 10);
        assert_eq!(
            editor.entries().first().map(|entry| entry.internal_name),
            Some("_launch")
        );
        assert!(!editor.is_modified());
        assert!(editor.is_default());

        let new_keys = parse_key_sequence_list("Ctrl+Alt+P, F9").unwrap();
        assert_eq!(
            format_key_sequence_list(&new_keys),
            "Ctrl+Alt+P, F9".to_string()
        );
        assert!(editor.set_keys(ShortcutActionId::RecordScreen, new_keys.clone()));
        assert!(editor.is_modified());
        assert!(!editor.is_default());
        assert_eq!(
            editor.keys(ShortcutActionId::RecordScreen),
            new_keys.as_slice()
        );
        assert_eq!(
            editor.saved_changes(),
            vec![(ShortcutActionId::RecordScreen, new_keys.clone())]
        );

        // Cancel/Revert restores saved values and clears modified.
        assert!(editor.reset_all());
        assert!(!editor.is_modified());
        assert_eq!(
            editor.keys(ShortcutActionId::RecordScreen),
            editor.default_keys(ShortcutActionId::RecordScreen)
        );

        // Apply commits pending values; Defaults restores catalog values.
        assert!(editor.set_keys(
            ShortcutActionId::FullScreen,
            parse_key_sequence_list("Ctrl+F12").unwrap()
        ));
        assert!(editor.commit());
        assert!(!editor.is_modified());
        assert_eq!(
            editor.saved_keys(ShortcutActionId::FullScreen),
            parse_key_sequence_list("Ctrl+F12").unwrap().as_slice()
        );
        assert!(!editor.commit());

        assert!(editor.restore_defaults());
        assert!(editor.is_modified());
        assert_eq!(
            editor.keys(ShortcutActionId::FullScreen),
            editor.default_keys(ShortcutActionId::FullScreen)
        );
        assert!(editor.is_default());
        editor.reset_all();
        assert_eq!(
            editor.keys(ShortcutActionId::FullScreen),
            parse_key_sequence_list("Ctrl+F12").unwrap().as_slice()
        );
    }

    #[test]
    fn key_sequence_list_parses_and_formats_roundtrip() {
        assert!(parse_key_sequence_list("  ").unwrap().is_empty());
        assert!(parse_key_sequence_list("Meta+Nope").is_err());
        for text in [
            "Print",
            "Meta+Shift+S",
            "Shift+Print",
            "Meta+Ctrl+Print",
            "Meta+Alt+R",
            "Meta+Ctrl+R",
            "Meta+Shift+R",
        ] {
            let keys = parse_key_sequence_list(text).unwrap();
            assert_eq!(format_key_sequence_list(&keys), text);
        }
        let two = parse_key_sequence_list("Meta+Shift+R, Meta+R").unwrap();
        assert_eq!(two.len(), 2);
        assert_eq!(format_key_sequence_list(&two), "Meta+Shift+R, Meta+R");
    }

    #[test]
    fn shortcut_editor_with_saved_overrides_initial_state() {
        let custom = vec![KeySequence::parse("Ctrl+Print").unwrap()];
        let mut editor =
            ShortcutEditor::with_saved(&[(ShortcutActionId::ActiveWindow, custom.clone())]);
        assert_eq!(editor.keys(ShortcutActionId::ActiveWindow), custom);
        assert!(!editor.is_modified());
        assert!(!editor.is_default());
        assert!(!editor.reset_action(ShortcutActionId::ActiveWindow));
        assert!(editor.set_keys(
            ShortcutActionId::ActiveWindow,
            vec![KeySequence::parse("Alt+Print").unwrap()]
        ));
        assert!(editor.reset_all());
        assert_eq!(editor.keys(ShortcutActionId::ActiveWindow), custom);
    }

    #[test]
    fn effects_match_activate_action_and_recording_toggle() {
        assert_eq!(
            effect_for_action(ShortcutActionId::FullScreen, false),
            ShortcutEffect::Capture(CaptureMode::AllScreens)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::CurrentMonitor, false),
            ShortcutEffect::Capture(CaptureMode::CurrentScreen)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::ActiveWindow, false),
            ShortcutEffect::Capture(CaptureMode::ActiveWindow)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::WindowUnderCursor, false),
            ShortcutEffect::Capture(CaptureMode::WindowUnderCursor)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::RectangularRegion, false),
            ShortcutEffect::Capture(CaptureMode::RectangularRegion)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::RecordRegion, false),
            ShortcutEffect::Record(RecordingMode::Region)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::RecordScreen, false),
            ShortcutEffect::Record(RecordingMode::Screen)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::RecordWindow, false),
            ShortcutEffect::Record(RecordingMode::Window)
        );
        assert_eq!(
            effect_for_action(ShortcutActionId::OpenWithoutScreenshot, false),
            ShortcutEffect::OpenWithoutScreenshot
        );
        // C++ activateAction has no branch for `_launch`/unknown names.
        assert_eq!(
            effect_for_action(ShortcutActionId::Launch, false),
            ShortcutEffect::None
        );
        assert_eq!(
            effect_for_action_name("Nope", false, None),
            ShortcutEffect::None
        );
        // While recording, any global action finishes the recording.
        for action in SHORTCUT_ACTIONS {
            assert_eq!(
                effect_for_action(action.id, true),
                ShortcutEffect::FinishRecording
            );
        }
    }

    #[derive(Default)]
    struct FakeKgaState {
        active: HashMap<Vec<String>, Vec<KeySequence>>,
        defaults: HashMap<Vec<String>, Vec<KeySequence>>,
        set_calls: Vec<(Vec<String>, Vec<KeySequence>, u32)>,
        do_registers: usize,
        get_components: usize,
    }

    fn fake_set(state: &mut FakeKgaState, id: &[String], keys: &[KeySequence], flags: u32) {
        state.set_calls.push((id.to_vec(), keys.to_vec(), flags));
        if flags & SHORTCUT_FLAG_IS_DEFAULT != 0 {
            state.defaults.insert(id.to_vec(), keys.to_vec());
        } else {
            state.active.insert(id.to_vec(), keys.to_vec());
        }
    }

    #[test]
    fn register_missing_defaults_preserves_custom_shortcuts() {
        let custom = vec![KeySequence::parse("Ctrl+Alt+P").unwrap()];
        let record_screen_id = action_id(ShortcutActionId::RecordScreen);
        let state = std::cell::RefCell::new(FakeKgaState::default());
        state
            .borrow_mut()
            .active
            .insert(record_screen_id.clone(), custom.clone());
        state.borrow_mut().defaults.insert(
            record_screen_id.clone(),
            vec![KeySequence::parse("Meta+Alt+R").unwrap()],
        );

        let applied = register_missing_defaults_with(
            &SHORTCUT_ACTIONS,
            action_id,
            |_| {
                state.borrow_mut().do_registers += 1;
                Ok(())
            },
            |id| Ok(state.borrow().active.get(id).cloned().unwrap_or_default()),
            |id, keys, flags| {
                fake_set(&mut state.borrow_mut(), id, keys, flags);
                Ok(())
            },
            || {
                state.borrow_mut().get_components += 1;
                Ok(())
            },
        )
        .unwrap();

        let expected = SHORTCUT_ACTIONS
            .iter()
            .filter(|action| {
                action.id != ShortcutActionId::RecordScreen && !action.default_keys.is_empty()
            })
            .count();
        {
            let guard = state.borrow();
            assert_eq!(applied.len(), expected);
            assert!(!applied.contains(&ShortcutActionId::RecordScreen));
            assert_eq!(guard.do_registers, SHORTCUT_ACTIONS.len());
            assert_eq!(guard.get_components, expected);
            assert_eq!(guard.active.get(&record_screen_id), Some(&custom));
            assert!(
                !guard
                    .set_calls
                    .iter()
                    .any(|(id, _, _)| id == &record_screen_id)
            );
            // Nenhuma chamada com flags=0 sobrescreve um atalho já ativo.
            assert!(!guard.set_calls.iter().any(|(id, _, flags)| {
                *flags == ACTIVE_SHORTCUT_FLAGS && id == &record_screen_id
            }));
            let applied_ids: Vec<_> = guard
                .set_calls
                .iter()
                .filter(|(_, _, flags)| *flags == ACTIVE_SHORTCUT_FLAGS)
                .map(|(id, _, _)| id.clone())
                .collect();
            assert_eq!(applied_ids.len(), expected);
            assert_eq!(
                guard
                    .set_calls
                    .iter()
                    .filter(|(_, _, flags)| *flags == DEFAULT_SHORTCUT_FLAGS)
                    .count(),
                expected
            );
        }

        // Segunda execução com todos os atalhos ativos não altera nada.
        let calls_before = state.borrow().set_calls.len();
        let applied_again = register_missing_defaults_with(
            &SHORTCUT_ACTIONS,
            action_id,
            |_| Ok(()),
            |id| Ok(state.borrow().active.get(id).cloned().unwrap_or_default()),
            |id, keys, flags| {
                fake_set(&mut state.borrow_mut(), id, keys, flags);
                Ok(())
            },
            || Ok(()),
        )
        .unwrap();
        assert!(applied_again.is_empty());
        assert_eq!(state.borrow().set_calls.len(), calls_before);
    }
}
