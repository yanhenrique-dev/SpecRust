//! D-Bus service lifecycle: primary instance registration, single-instance
//! forwarding and signal emission.

use zbus::blocking::Connection;

use crate::events::EventQueue;
use crate::interface::SpecRustObject;
use crate::kdbus::{FdoApplicationIface, KdbusServiceIface, forward_command_line};

/// Service name used by `KDBusService::Unique` (matches the installed
/// `org.specrust.SpecRust.service`).
pub const UNIQUE_SERVICE_NAME: &str = "org.specrust.SpecRust";
/// Public adapter service name (matches `X-DBUS-ServiceName` and
/// `Main.cpp` `registerService("org.specrust.SpecRust")`).
pub const PUBLIC_SERVICE_NAME: &str = "org.specrust.SpecRust";

/// Error type for D-Bus service/client operations.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("D-Bus error: {0}")]
    Dbus(String),
    #[error("invalid D-Bus reply: {0}")]
    Reply(String),
}

impl From<zbus::Error> for IpcError {
    fn from(error: zbus::Error) -> Self {
        Self::Dbus(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceNames {
    pub unique: String,
    pub public: String,
}

impl Default for ServiceNames {
    fn default() -> Self {
        Self {
            unique: UNIQUE_SERVICE_NAME.to_string(),
            public: PUBLIC_SERVICE_NAME.to_string(),
        }
    }
}

impl ServiceNames {
    pub fn new(unique: impl Into<String>, public: impl Into<String>) -> Self {
        Self {
            unique: unique.into(),
            public: public.into(),
        }
    }
}

/// Result of the unique-instance startup sequence.
pub enum UniqueOutcome {
    /// This process became the primary instance owning the unique name and
    /// serving `org.specrust.SpecRust` + `KDBusService`/`Application`.
    Primary(ServiceHandle),
    /// Another instance owns the unique name; its `CommandLine` returned the
    /// exit status that this duplicate process should use.
    Forwarded { exit_status: i32 },
    /// `--new-instance`: independent process without any D-Bus registration.
    Independent,
}

/// Handle for the primary instance; keeps the connection alive and emits the
/// 4 public signals.
pub struct ServiceHandle {
    connection: Connection,
    events: EventQueue,
    names: ServiceNames,
}

impl ServiceHandle {
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    pub fn events(&self) -> &EventQueue {
        &self.events
    }

    pub fn names(&self) -> &ServiceNames {
        &self.names
    }

    pub fn emit_screenshot_taken(&self, file_name: &str) -> Result<(), IpcError> {
        self.connection.emit_signal(
            None::<&str>,
            "/",
            "org.specrust.SpecRust",
            "ScreenshotTaken",
            &(file_name,),
        )?;
        Ok(())
    }

    pub fn emit_screenshot_failed(&self, message: &str) -> Result<(), IpcError> {
        self.connection.emit_signal(
            None::<&str>,
            "/",
            "org.specrust.SpecRust",
            "ScreenshotFailed",
            &(message,),
        )?;
        Ok(())
    }

    pub fn emit_recording_taken(&self, file_name: &str) -> Result<(), IpcError> {
        self.connection.emit_signal(
            None::<&str>,
            "/",
            "org.specrust.SpecRust",
            "RecordingTaken",
            &(file_name,),
        )?;
        Ok(())
    }

    pub fn emit_recording_failed(&self, message: &str) -> Result<(), IpcError> {
        self.connection.emit_signal(
            None::<&str>,
            "/",
            "org.specrust.SpecRust",
            "RecordingFailed",
            &(message,),
        )?;
        Ok(())
    }
}

/// Start the unique D-Bus instance.
///
/// - `new_instance` (`--new-instance`, CLI-18/DB-18): returns
///   [`UniqueOutcome::Independent`] without registering any name or object.
/// - If the unique name is free: builds the connection serving `/` and
///   `/MainApplication`, claims the unique name and then the public alias
///   (failure to claim the public alias is ignored like
///   `QDBusConnection::registerService` in Main.cpp).
/// - If the unique name is taken (`zbus::Error::NameTaken`): forwards
///   `arguments`/`working_directory` through
///   `org.kde.KDBusService.CommandLine` to the existing instance.
pub fn start_unique_service(
    names: &ServiceNames,
    new_instance: bool,
    arguments: &[String],
    working_directory: &str,
) -> Result<UniqueOutcome, IpcError> {
    if new_instance {
        return Ok(UniqueOutcome::Independent);
    }
    let events = EventQueue::new();
    // DoNotQueue only: neither AllowReplacement nor ReplaceExisting, so a
    // duplicate instance cannot steal the unique name (Qt KDBusService uses
    // the default non-replacing registration).
    let builder = zbus::blocking::connection::Builder::session()?
        .allow_name_replacements(false)
        .replace_existing_names(false)
        .serve_at("/", SpecRustObject::new(events.clone()))?
        .serve_at("/MainApplication", KdbusServiceIface::new(events.clone()))?
        .serve_at("/MainApplication", FdoApplicationIface::new(events.clone()))?
        .name(names.unique.as_str())?;
    match builder.build() {
        Ok(connection) => {
            // Public alias: Main.cpp ignores registerService() failure.
            // No rebrand o app ID e o nome publico coincidem, entao a
            // requisicao extra so roda quando diferem.
            if names.public != names.unique
                && let Err(error) = connection.request_name_with_flags(
                    names.public.as_str(),
                    zbus::fdo::RequestNameFlags::DoNotQueue.into(),
                )
                && !matches!(error, zbus::Error::NameTaken)
            {
                return Err(error.into());
            }
            Ok(UniqueOutcome::Primary(ServiceHandle {
                connection,
                events,
                names: names.clone(),
            }))
        }
        Err(zbus::Error::NameTaken) => {
            let exit_status = forward_command_line(&names.unique, arguments, working_directory)?;
            Ok(UniqueOutcome::Forwarded { exit_status })
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_service_names_match_desktop_and_service_files() {
        let names = ServiceNames::default();
        assert_eq!(names.unique, "org.specrust.SpecRust");
        assert_eq!(names.public, "org.specrust.SpecRust");
    }

    #[test]
    fn new_instance_returns_independent_without_bus() {
        // Must not touch the session bus at all.
        let outcome = start_unique_service(&ServiceNames::default(), true, &[], "").unwrap();
        assert!(matches!(outcome, UniqueOutcome::Independent));
    }
}
