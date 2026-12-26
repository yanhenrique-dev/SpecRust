//! D-Bus/IPC core for the Rust Spectacle migration (F7.2).
//!
//! Ports:
//! - `org.kde.Spectacle` at `/` (9 adapter methods + `StartAgent` per ADR-0013
//!   and 4 signals), `fixtures/dbus/org.kde.Spectacle.xml`;
//! - `KDBusService::Unique` equivalent (`org.kde.KDBusService` at
//!   `/MainApplication`, `org.freedesktop.Application` activation) and
//!   `--new-instance` bypass;
//! - `ShortcutActions` catalog and `KGlobalAccel` D-Bus registration/reading;
//! - packaging assets (`.desktop` with 9 actions, D-Bus service and systemd
//!   unit) parsing/parity.
#![forbid(unsafe_code)]

pub mod events;
pub mod interface;
pub mod kdbus;
pub mod packaging;
pub mod service;
pub mod shortcuts;
pub mod unity;

pub use events::{ActionRequest, ActivationRequest, EventQueue, IpcEvent, OpenRequest};
pub use interface::{DbusCommand, ResolvedCommand, SpectacleIface, SpectacleObject, TriBool};
pub use kdbus::{
    FdoApplicationIface, KdbusServiceIface, forward_activate, forward_activate_action,
    forward_command_line, forward_open,
};
pub use packaging::{
    APPSTREAM_FILE, DBUS_SERVICE_FILE, DEFAULT_BINDIR, DESKTOP_ENTRY_CMAKE, DbusServiceFile,
    DesktopActionEntry, DesktopEntry, NOTIFY_EVENT_IDS, NOTIFYRC_FILE, NotifyEvent, NotifyRc,
    PackagingError, SYSTEMD_SERVICE_TEMPLATE, SystemdServiceFile, activation_from_desktop_action,
    cli_args_for_action, desktop_action_cli_args, materialize, parse_dbus_service_file,
    parse_desktop_entry, parse_notifyrc, parse_systemd_service_file,
};
pub use service::{
    IpcError, PUBLIC_SERVICE_NAME, ServiceHandle, ServiceNames, UNIQUE_SERVICE_NAME, UniqueOutcome,
    start_unique_service,
};
pub use shortcuts::{
    ACTIVE_SHORTCUT_FLAGS, COMPONENT_FRIENDLY_NAME, COMPONENT_IFACE, COMPONENT_NAME,
    COMPONENT_PATH, DEFAULT_SHORTCUT_FLAGS, KGLOBALACCEL_IFACE, KGLOBALACCEL_PATH,
    KGLOBALACCEL_SERVICE, KGlobalAccelClient, KeySequence, KeySequenceError, PressedShortcut,
    SHORTCUT_ACTIONS, SHORTCUT_FLAG_IS_DEFAULT, SHORTCUT_FLAG_NO_AUTOLOADING,
    SHORTCUT_FLAG_SET_PRESENT, ShortcutAction, ShortcutActionId, ShortcutEditor,
    ShortcutEditorEntry, ShortcutEffect, action_by_id, action_by_name, action_id, action_id_for,
    effect_for_action, effect_for_action_name, format_key_sequence_list, parse_key_sequence_list,
    parse_pressed_signal,
};
pub use unity::{
    UNITY_INTERFACE, UNITY_PATH, UNITY_UPDATE_MEMBER, emit_unity_launcher_update,
    progress_properties, reset_properties, started_properties, stopped_properties,
};
