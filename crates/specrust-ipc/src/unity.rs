//! Unity Launcher progress integration (port of
//! `SpectacleCore::unityLauncherUpdate`).
//!
//! The app emits `com.canonical.Unity.LauncherEntry.Update` on
//! `/org/specrust/SpecRust` with the desktop file name and a property map:
//! - startup/reset: `progress-visible=false` and `progress=0.0`;
//! - delay animation running: `progress-visible=true`;
//! - progress change: `progress=<0.0..=1.0>`;
//! - animation stopped: `progress-visible=false`.

use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use crate::service::IpcError;

pub const UNITY_INTERFACE: &str = "com.canonical.Unity.LauncherEntry";
pub const UNITY_PATH: &str = "/org/specrust/SpecRust";
pub const UNITY_UPDATE_MEMBER: &str = "Update";

const PROGRESS_VISIBLE: &str = "progress-visible";
const PROGRESS: &str = "progress";

fn bool_properties(key: &str, value: bool) -> HashMap<String, OwnedValue> {
    let mut map = HashMap::new();
    map.insert(key.to_string(), OwnedValue::from(value));
    map
}

fn f64_properties(key: &str, value: f64) -> HashMap<String, OwnedValue> {
    let mut map = HashMap::new();
    map.insert(key.to_string(), OwnedValue::from(value));
    map
}

/// Constructor reset (`SpectacleCore::SpecRustCore`): hides any progress
/// left over by a previous crashed/closed instance.
pub fn reset_properties() -> HashMap<String, OwnedValue> {
    let mut map = bool_properties(PROGRESS_VISIBLE, false);
    map.insert(PROGRESS.to_string(), OwnedValue::from(0.0f64));
    map
}

/// `QVariantAnimation::stateChanged(Running)`.
pub fn started_properties() -> HashMap<String, OwnedValue> {
    bool_properties(PROGRESS_VISIBLE, true)
}

/// `QVariantAnimation::valueChanged` (0.0..=1.0).
pub fn progress_properties(progress: f64) -> HashMap<String, OwnedValue> {
    f64_properties(PROGRESS, progress)
}

/// `QVariantAnimation::stateChanged(Stopped)`.
pub fn stopped_properties() -> HashMap<String, OwnedValue> {
    bool_properties(PROGRESS_VISIBLE, false)
}

/// Emit `com.canonical.Unity.LauncherEntry.Update` with `desktop_entry`
/// (e.g. `org.specrust.SpecRust`) and `properties`.
pub fn emit_unity_launcher_update(
    connection: &Connection,
    desktop_entry: &str,
    properties: &HashMap<String, OwnedValue>,
) -> Result<(), IpcError> {
    connection.emit_signal(
        None::<&str>,
        UNITY_PATH,
        UNITY_INTERFACE,
        UNITY_UPDATE_MEMBER,
        &(desktop_entry.to_string(), properties.clone()),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get_bool(map: &HashMap<String, OwnedValue>, key: &str) -> Option<bool> {
        map.get(key)
            .and_then(|value| bool::try_from(value.try_clone().ok()?).ok())
    }

    fn get_f64(map: &HashMap<String, OwnedValue>, key: &str) -> Option<f64> {
        map.get(key)
            .and_then(|value| f64::try_from(value.try_clone().ok()?).ok())
    }

    #[test]
    fn reset_sends_both_properties() {
        let map = reset_properties();
        assert_eq!(map.len(), 2);
        assert_eq!(get_bool(&map, PROGRESS_VISIBLE), Some(false));
        assert_eq!(get_f64(&map, PROGRESS), Some(0.0));
    }

    #[test]
    fn started_progress_stopped_match_upstream_updates() {
        let started = started_properties();
        assert_eq!(started.len(), 1);
        assert_eq!(get_bool(&started, PROGRESS_VISIBLE), Some(true));

        let progress = progress_properties(0.25);
        assert_eq!(progress.len(), 1);
        assert_eq!(get_f64(&progress, PROGRESS), Some(0.25));

        let stopped = stopped_properties();
        assert_eq!(stopped.len(), 1);
        assert_eq!(get_bool(&stopped, PROGRESS_VISIBLE), Some(false));
    }

    #[test]
    fn constants_match_cpp_signal() {
        assert_eq!(UNITY_INTERFACE, "com.canonical.Unity.LauncherEntry");
        assert_eq!(UNITY_PATH, "/org/specrust/SpecRust");
        assert_eq!(UNITY_UPDATE_MEMBER, "Update");
    }
}
