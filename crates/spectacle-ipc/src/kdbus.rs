//! KDBusService::Unique equivalent: `org.kde.KDBusService` and
//! `org.freedesktop.Application` at `/MainApplication` plus activation
//! forwarding helpers.

use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use crate::events::{ActionRequest, ActivationRequest, EventQueue, IpcEvent, OpenRequest};
use crate::service::IpcError;

/// `/MainApplication` interface `org.kde.KDBusService` (CommandLine).
#[derive(Clone)]
pub struct KdbusServiceIface {
    events: EventQueue,
}

impl KdbusServiceIface {
    pub fn new(events: EventQueue) -> Self {
        Self { events }
    }
}

#[zbus::interface(name = "org.kde.KDBusService")]
impl KdbusServiceIface {
    /// Called by a duplicate instance; returns the exit status for it.
    fn command_line(
        &self,
        arguments: Vec<String>,
        working_directory: String,
        platform_data: HashMap<String, OwnedValue>,
    ) -> i32 {
        self.events.push(IpcEvent::Activation(ActivationRequest {
            arguments,
            working_directory,
            platform_data,
        }));
        0
    }
}

/// `/MainApplication` interface `org.freedesktop.Application` (desktop-file
/// D-Bus activation and action activation, e.g. `X-DBUS-ServiceName`).
#[derive(Clone)]
pub struct FdoApplicationIface {
    events: EventQueue,
}

impl FdoApplicationIface {
    pub fn new(events: EventQueue) -> Self {
        Self { events }
    }
}

#[zbus::interface(name = "org.freedesktop.Application")]
impl FdoApplicationIface {
    fn activate(&self, platform_data: HashMap<String, OwnedValue>) {
        self.events.push(IpcEvent::Activation(ActivationRequest {
            arguments: Vec::new(),
            working_directory: String::new(),
            platform_data,
        }));
    }

    fn open(&self, uris: Vec<String>, platform_data: HashMap<String, OwnedValue>) {
        self.events.push(IpcEvent::OpenRequest(OpenRequest {
            uris,
            platform_data,
        }));
    }

    fn activate_action(
        &self,
        action_name: String,
        parameter: Vec<OwnedValue>,
        platform_data: HashMap<String, OwnedValue>,
    ) {
        self.events.push(IpcEvent::Action(ActionRequest {
            action_name,
            parameter,
            platform_data,
        }));
    }
}

/// Forward `org.kde.KDBusService.CommandLine` to an existing instance and
/// return its exit status.
pub fn forward_command_line(
    destination: &str,
    arguments: &[String],
    working_directory: &str,
) -> Result<i32, IpcError> {
    let connection = Connection::session()?;
    let platform_data: HashMap<String, OwnedValue> = HashMap::new();
    let body = (
        arguments.to_vec(),
        working_directory.to_string(),
        platform_data,
    );
    let reply = connection.call_method(
        Some(destination),
        "/MainApplication",
        Some("org.kde.KDBusService"),
        "CommandLine",
        &body,
    )?;
    let (status,): (i32,) = reply
        .body()
        .deserialize()
        .map_err(|error| IpcError::Reply(error.to_string()))?;
    Ok(status)
}

/// Forward `org.freedesktop.Application.Activate` to an existing instance.
pub fn forward_activate(destination: &str) -> Result<(), IpcError> {
    let connection = Connection::session()?;
    let platform_data: HashMap<String, OwnedValue> = HashMap::new();
    connection.call_method(
        Some(destination),
        "/MainApplication",
        Some("org.freedesktop.Application"),
        "Activate",
        &(platform_data,),
    )?;
    Ok(())
}

/// Forward `org.freedesktop.Application.Open` to an existing instance.
pub fn forward_open(destination: &str, uris: &[String]) -> Result<(), IpcError> {
    let connection = Connection::session()?;
    let platform_data: HashMap<String, OwnedValue> = HashMap::new();
    connection.call_method(
        Some(destination),
        "/MainApplication",
        Some("org.freedesktop.Application"),
        "Open",
        &(uris.to_vec(), platform_data),
    )?;
    Ok(())
}

/// Forward `org.freedesktop.Application.ActivateAction` to an existing
/// instance (desktop actions / global shortcut activation).
pub fn forward_activate_action(
    destination: &str,
    action_name: &str,
    parameter: &[OwnedValue],
) -> Result<(), IpcError> {
    let connection = Connection::session()?;
    let platform_data: HashMap<String, OwnedValue> = HashMap::new();
    connection.call_method(
        Some(destination),
        "/MainApplication",
        Some("org.freedesktop.Application"),
        "ActivateAction",
        &(action_name.to_string(), parameter.to_vec(), platform_data),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interface::{DbusCommand, TriBool};

    #[test]
    fn kdbus_command_line_pushes_activation_event() {
        let queue = EventQueue::new();
        let iface = KdbusServiceIface::new(queue.clone());
        let data = HashMap::new();
        assert_eq!(
            iface.command_line(vec!["spectacle".into(), "-r".into()], "/tmp".into(), data),
            0
        );
        let events = queue.drain();
        assert_eq!(events.len(), 1);
        match &events[0] {
            IpcEvent::Activation(request) => {
                assert_eq!(request.arguments, vec!["spectacle", "-r"]);
                assert_eq!(request.working_directory, "/tmp");
                assert!(request.platform_data.is_empty());
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn fdo_application_methods_push_activation_open_and_action_events() {
        let queue = EventQueue::new();
        let iface = FdoApplicationIface::new(queue.clone());
        iface.activate(HashMap::new());
        iface.open(vec!["file:///tmp/a.png".into()], HashMap::new());
        iface.activate_action(
            "RecordRegion".into(),
            vec![OwnedValue::from(1i32)],
            HashMap::new(),
        );
        let events = queue.drain();
        assert_eq!(events.len(), 3);
        assert!(matches!(&events[0], IpcEvent::Activation(r) if r.arguments.is_empty()));
        assert!(
            matches!(&events[1], IpcEvent::OpenRequest(r) if r.uris == vec!["file:///tmp/a.png"])
        );
        assert!(
            matches!(&events[2], IpcEvent::Action(r) if r.action_name == "RecordRegion" && r.parameter.len() == 1)
        );
        // Keep the command import used in this test module.
        let _ = IpcEvent::Command(DbusCommand::FullScreen {
            include_pointer: TriBool::UseSetting,
        });
    }
}
