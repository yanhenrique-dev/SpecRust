//! `org.specrust.SpecRust` D-Bus interface at `/` (port of SpectacleDBusAdapter).

use std::collections::HashMap;
use std::fmt::Write;

use zbus::fdo;
use zbus::message;
use zbus::names::InterfaceName;
use zbus::object_server::{DispatchResult2, Interface, SignalEmitter};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, ObjectServer};

use specrust_config::Settings;
use specrust_domain::{CaptureMode, RecordingMode};

use crate::events::{EventQueue, IpcEvent};

/// Tri-state `int` arguments from the public D-Bus API (-1/0/1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriBool {
    UseSetting,
    False,
    True,
}

impl TriBool {
    /// C++ semantics: `arg == -1 ? setting : bool(arg)`.
    pub const fn from_i32(value: i32) -> Self {
        match value {
            -1 => Self::UseSetting,
            0 => Self::False,
            _ => Self::True,
        }
    }

    pub const fn resolve(self, setting: bool) -> bool {
        match self {
            Self::UseSetting => setting,
            Self::False => false,
            Self::True => true,
        }
    }
}

/// Semantic command emitted by the `org.specrust.SpecRust` interface methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbusCommand {
    FullScreen {
        include_pointer: TriBool,
    },
    CurrentScreen {
        include_pointer: TriBool,
    },
    ActiveWindow {
        include_decorations: TriBool,
        include_pointer: TriBool,
        include_shadow: TriBool,
    },
    WindowUnderCursor {
        include_decorations: TriBool,
        include_pointer: TriBool,
        include_shadow: TriBool,
    },
    RectangularRegion {
        include_pointer: TriBool,
    },
    RecordRegion {
        include_pointer: TriBool,
    },
    RecordScreen {
        include_pointer: TriBool,
    },
    RecordWindow {
        include_pointer: TriBool,
    },
    OpenWithoutScreenshot,
    /// ADR-0013: XML-only method, behaves like `OpenWithoutScreenshot`.
    StartAgent,
}

/// Command with `-1` arguments resolved against the current settings
/// (matches SpectacleDBusAdapter.cpp calls into SpecRustCore).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedCommand {
    Capture {
        mode: CaptureMode,
        include_pointer: bool,
        include_decorations: bool,
        include_shadow: bool,
    },
    Record {
        mode: RecordingMode,
        include_pointer: bool,
    },
    OpenWithoutScreenshot,
}

impl DbusCommand {
    pub fn resolve(self, settings: &Settings) -> ResolvedCommand {
        let gui = &settings.gui;
        match self {
            DbusCommand::FullScreen { include_pointer } => ResolvedCommand::Capture {
                mode: CaptureMode::AllScreens,
                include_pointer: include_pointer.resolve(gui.include_pointer),
                include_decorations: true,
                include_shadow: gui.include_shadow,
            },
            DbusCommand::CurrentScreen { include_pointer } => ResolvedCommand::Capture {
                mode: CaptureMode::CurrentScreen,
                include_pointer: include_pointer.resolve(gui.include_pointer),
                include_decorations: true,
                include_shadow: gui.include_shadow,
            },
            DbusCommand::ActiveWindow {
                include_decorations,
                include_pointer,
                include_shadow,
            } => ResolvedCommand::Capture {
                mode: CaptureMode::ActiveWindow,
                include_pointer: include_pointer.resolve(gui.include_pointer),
                include_decorations: include_decorations.resolve(gui.include_decorations),
                include_shadow: include_shadow.resolve(gui.include_shadow),
            },
            DbusCommand::WindowUnderCursor {
                include_decorations,
                include_pointer,
                include_shadow,
            } => ResolvedCommand::Capture {
                mode: CaptureMode::WindowUnderCursor,
                include_pointer: include_pointer.resolve(gui.include_pointer),
                include_decorations: include_decorations.resolve(gui.include_decorations),
                include_shadow: include_shadow.resolve(gui.include_shadow),
            },
            DbusCommand::RectangularRegion { include_pointer } => ResolvedCommand::Capture {
                mode: CaptureMode::RectangularRegion,
                include_pointer: include_pointer.resolve(gui.include_pointer),
                include_decorations: false,
                include_shadow: gui.include_shadow,
            },
            DbusCommand::RecordRegion { include_pointer } => ResolvedCommand::Record {
                mode: RecordingMode::Region,
                include_pointer: include_pointer.resolve(gui.video_include_pointer),
            },
            DbusCommand::RecordScreen { include_pointer } => ResolvedCommand::Record {
                mode: RecordingMode::Screen,
                include_pointer: include_pointer.resolve(gui.video_include_pointer),
            },
            DbusCommand::RecordWindow { include_pointer } => ResolvedCommand::Record {
                mode: RecordingMode::Window,
                include_pointer: include_pointer.resolve(gui.video_include_pointer),
            },
            DbusCommand::OpenWithoutScreenshot | DbusCommand::StartAgent => {
                ResolvedCommand::OpenWithoutScreenshot
            }
        }
    }
}

/// zbus interface `org.specrust.SpecRust` at `/`.
#[derive(Clone)]
pub struct SpecRustIface {
    events: EventQueue,
}

impl SpecRustIface {
    pub fn new(events: EventQueue) -> Self {
        Self { events }
    }

    fn push(&self, command: DbusCommand) {
        self.events.push(IpcEvent::Command(command));
    }
}

#[zbus::interface(name = "org.specrust.SpecRust")]
impl SpecRustIface {
    fn full_screen(&self, include_mouse_pointer: i32) {
        self.push(DbusCommand::FullScreen {
            include_pointer: TriBool::from_i32(include_mouse_pointer),
        });
    }

    fn current_screen(&self, include_mouse_pointer: i32) {
        self.push(DbusCommand::CurrentScreen {
            include_pointer: TriBool::from_i32(include_mouse_pointer),
        });
    }

    fn active_window(
        &self,
        include_window_decorations: i32,
        include_mouse_pointer: i32,
        include_window_shadow: i32,
    ) {
        self.push(DbusCommand::ActiveWindow {
            include_decorations: TriBool::from_i32(include_window_decorations),
            include_pointer: TriBool::from_i32(include_mouse_pointer),
            include_shadow: TriBool::from_i32(include_window_shadow),
        });
    }

    fn window_under_cursor(
        &self,
        include_window_decorations: i32,
        include_mouse_pointer: i32,
        include_window_shadow: i32,
    ) {
        self.push(DbusCommand::WindowUnderCursor {
            include_decorations: TriBool::from_i32(include_window_decorations),
            include_pointer: TriBool::from_i32(include_mouse_pointer),
            include_shadow: TriBool::from_i32(include_window_shadow),
        });
    }

    fn rectangular_region(&self, include_mouse_pointer: i32) {
        self.push(DbusCommand::RectangularRegion {
            include_pointer: TriBool::from_i32(include_mouse_pointer),
        });
    }

    fn record_region(&self, include_mouse_pointer: i32) {
        self.push(DbusCommand::RecordRegion {
            include_pointer: TriBool::from_i32(include_mouse_pointer),
        });
    }

    fn record_screen(&self, include_mouse_pointer: i32) {
        self.push(DbusCommand::RecordScreen {
            include_pointer: TriBool::from_i32(include_mouse_pointer),
        });
    }

    fn record_window(&self, include_mouse_pointer: i32) {
        self.push(DbusCommand::RecordWindow {
            include_pointer: TriBool::from_i32(include_mouse_pointer),
        });
    }

    fn open_without_screenshot(&self) {
        self.push(DbusCommand::OpenWithoutScreenshot);
    }

    /// ADR-0013: XML-only `StartAgent` method; opens the GUI without capture.
    fn start_agent(&self) {
        self.push(DbusCommand::StartAgent);
    }

    #[zbus(signal)]
    pub async fn screenshot_taken(emitter: &SignalEmitter<'_>, file_name: &str)
    -> zbus::Result<()>;

    #[zbus(signal)]
    pub async fn screenshot_failed(emitter: &SignalEmitter<'_>, message: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    pub async fn recording_taken(emitter: &SignalEmitter<'_>, file_name: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    pub async fn recording_failed(emitter: &SignalEmitter<'_>, message: &str) -> zbus::Result<()>;
}

/// Wrapper around [`SpecRustIface`] that serves the interface at `/` with an
/// introspection XML matching the C++ `SpectacleDBusAdapter` (camelCase
/// argument names and `org.freedesktop.DBus.Method.NoReply` annotations),
/// plus `StartAgent` per ADR-0013. Dispatch is delegated to the generated
/// `SpecRustIface` `Interface` implementation.
pub struct SpecRustObject {
    inner: SpecRustIface,
}

impl SpecRustObject {
    pub fn new(events: EventQueue) -> Self {
        Self {
            inner: SpecRustIface::new(events),
        }
    }

    pub fn iface(&self) -> &SpecRustIface {
        &self.inner
    }

    /// Exact interface fragment written by [`Interface::introspect_to_writer`].
    pub fn introspection_fragment(level: usize) -> String {
        let pad = " ".repeat(level);
        let arg = format!("{}  ", pad);
        let ann = format!("{}  ", pad);
        let mut xml = String::new();
        writeln!(xml, "{pad}<interface name=\"org.specrust.SpecRust\">").unwrap();
        for (signal, arg_name) in [
            ("ScreenshotTaken", "fileName"),
            ("ScreenshotFailed", "message"),
            ("RecordingTaken", "fileName"),
            ("RecordingFailed", "message"),
        ] {
            writeln!(xml, "{arg}<signal name=\"{signal}\">").unwrap();
            writeln!(
                xml,
                "{arg}  <arg name=\"{arg_name}\" type=\"s\" direction=\"out\"/>"
            )
            .unwrap();
            writeln!(xml, "{arg}</signal>").unwrap();
        }
        let methods: [(&str, &[(&str, &str)]); 10] = [
            ("FullScreen", &[("includeMousePointer", "i")]),
            ("CurrentScreen", &[("includeMousePointer", "i")]),
            (
                "ActiveWindow",
                &[
                    ("includeWindowDecorations", "i"),
                    ("includeMousePointer", "i"),
                    ("includeWindowShadow", "i"),
                ],
            ),
            (
                "WindowUnderCursor",
                &[
                    ("includeWindowDecorations", "i"),
                    ("includeMousePointer", "i"),
                    ("includeWindowShadow", "i"),
                ],
            ),
            ("RectangularRegion", &[("includeMousePointer", "i")]),
            ("RecordRegion", &[("includeMousePointer", "i")]),
            ("RecordScreen", &[("includeMousePointer", "i")]),
            ("RecordWindow", &[("includeMousePointer", "i")]),
            ("OpenWithoutScreenshot", &[]),
            ("StartAgent", &[]),
        ];
        for (method, args) in methods {
            writeln!(xml, "{arg}<method name=\"{method}\">").unwrap();
            for (name, ty) in args {
                writeln!(
                    xml,
                    "{ann}  <arg name=\"{name}\" type=\"{ty}\" direction=\"in\"/>"
                )
                .unwrap();
            }
            // The 9 C++ adapter slots are Q_NOREPLY; StartAgent (ADR-0013)
            // mirrors the published XML, which has no annotation.
            if method != "StartAgent" {
                writeln!(
                    xml,
                    "{ann}  <annotation name=\"org.freedesktop.DBus.Method.NoReply\" value=\"true\"/>"
                )
                .unwrap();
            }
            writeln!(xml, "{arg}</method>").unwrap();
        }
        writeln!(xml, "{pad}</interface>").unwrap();
        xml
    }
}

impl SpecRustObject {
    fn introspect_into(writer: &mut dyn Write, level: usize) {
        writer
            .write_str(&Self::introspection_fragment(level))
            .unwrap();
    }
}

#[zbus::export::async_trait::async_trait]
impl Interface for SpecRustObject {
    fn name() -> InterfaceName<'static> {
        InterfaceName::from_static_str_unchecked("org.specrust.SpecRust")
    }

    fn spawn_tasks_for_methods(&self) -> bool {
        // Preserve D-Bus call order for the command queue, like Qt's adaptor.
        false
    }

    async fn get(
        &self,
        property_name: &str,
        server: &ObjectServer,
        connection: &Connection,
        header: Option<&message::Header<'_>>,
        emitter: &SignalEmitter<'_>,
    ) -> Option<fdo::Result<OwnedValue>> {
        Interface::get(
            &self.inner,
            property_name,
            server,
            connection,
            header,
            emitter,
        )
        .await
    }

    async fn get_all(
        &self,
        server: &ObjectServer,
        connection: &Connection,
        header: Option<&message::Header<'_>>,
        emitter: &SignalEmitter<'_>,
    ) -> fdo::Result<HashMap<String, OwnedValue>> {
        Interface::get_all(&self.inner, server, connection, header, emitter).await
    }

    fn set<'call>(
        &'call self,
        property_name: &'call str,
        value: &'call Value<'_>,
        server: &'call ObjectServer,
        connection: &'call Connection,
        header: Option<&'call message::Header<'_>>,
        emitter: &'call SignalEmitter<'_>,
    ) -> DispatchResult2<'call> {
        Interface::set(
            &self.inner,
            property_name,
            value,
            server,
            connection,
            header,
            emitter,
        )
    }

    async fn set_mut(
        &mut self,
        property_name: &str,
        value: &Value<'_>,
        server: &ObjectServer,
        connection: &Connection,
        header: Option<&message::Header<'_>>,
        emitter: &SignalEmitter<'_>,
    ) -> Option<fdo::Result<()>> {
        Interface::set_mut(
            &mut self.inner,
            property_name,
            value,
            server,
            connection,
            header,
            emitter,
        )
        .await
    }

    fn call<'call>(
        &'call self,
        server: &'call ObjectServer,
        connection: &'call Connection,
        msg: &'call message::Message,
        name: zbus::names::MemberName<'call>,
    ) -> DispatchResult2<'call> {
        Interface::call(&self.inner, server, connection, msg, name)
    }

    fn call_mut<'call>(
        &'call mut self,
        server: &'call ObjectServer,
        connection: &'call Connection,
        msg: &'call message::Message,
        name: zbus::names::MemberName<'call>,
    ) -> DispatchResult2<'call> {
        Interface::call_mut(&mut self.inner, server, connection, msg, name)
    }

    fn introspect_to_writer(&self, writer: &mut dyn Write, level: usize) {
        Self::introspect_into(writer, level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use specrust_config::{DefaultLocations, KConfigFile};

    fn settings() -> Settings {
        let mut settings = Settings::from_kconfig(
            &KConfigFile::default(),
            &DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"),
        );
        settings.gui.include_pointer = true;
        settings.gui.include_decorations = false;
        settings.gui.include_shadow = true;
        settings.gui.video_include_pointer = false;
        settings
    }

    #[test]
    fn tri_bool_matches_upstream_int_semantics() {
        assert_eq!(TriBool::from_i32(-1), TriBool::UseSetting);
        assert_eq!(TriBool::from_i32(0), TriBool::False);
        assert_eq!(TriBool::from_i32(1), TriBool::True);
        assert_eq!(TriBool::from_i32(5), TriBool::True);
        assert_eq!(TriBool::from_i32(-2), TriBool::True);
        assert!(TriBool::UseSetting.resolve(true));
        assert!(!TriBool::UseSetting.resolve(false));
        assert!(!TriBool::False.resolve(true));
        assert!(TriBool::True.resolve(false));
    }

    #[test]
    fn full_and_current_screen_resolve_pointer_and_defaults() {
        let s = settings();
        let full = DbusCommand::FullScreen {
            include_pointer: TriBool::UseSetting,
        }
        .resolve(&s);
        assert_eq!(
            full,
            ResolvedCommand::Capture {
                mode: CaptureMode::AllScreens,
                include_pointer: true,
                include_decorations: true,
                include_shadow: true,
            }
        );
        let current = DbusCommand::CurrentScreen {
            include_pointer: TriBool::False,
        }
        .resolve(&s);
        assert_eq!(
            current,
            ResolvedCommand::Capture {
                mode: CaptureMode::CurrentScreen,
                include_pointer: false,
                include_decorations: true,
                include_shadow: true,
            }
        );
    }

    #[test]
    fn active_window_and_under_cursor_resolve_tristates_independently() {
        let s = settings();
        let resolved = DbusCommand::ActiveWindow {
            include_decorations: TriBool::UseSetting,
            include_pointer: TriBool::True,
            include_shadow: TriBool::UseSetting,
        }
        .resolve(&s);
        assert_eq!(
            resolved,
            ResolvedCommand::Capture {
                mode: CaptureMode::ActiveWindow,
                include_pointer: true,
                include_decorations: false,
                include_shadow: true,
            }
        );
        let resolved = DbusCommand::WindowUnderCursor {
            include_decorations: TriBool::True,
            include_pointer: TriBool::False,
            include_shadow: TriBool::False,
        }
        .resolve(&s);
        assert_eq!(
            resolved,
            ResolvedCommand::Capture {
                mode: CaptureMode::WindowUnderCursor,
                include_pointer: false,
                include_decorations: true,
                include_shadow: false,
            }
        );
    }

    #[test]
    fn rectangular_region_forces_decorations_false_and_uses_shadow_setting() {
        let s = settings();
        let resolved = DbusCommand::RectangularRegion {
            include_pointer: TriBool::UseSetting,
        }
        .resolve(&s);
        assert_eq!(
            resolved,
            ResolvedCommand::Capture {
                mode: CaptureMode::RectangularRegion,
                include_pointer: true,
                include_decorations: false,
                include_shadow: true,
            }
        );
    }

    #[test]
    fn record_commands_resolve_video_pointer_setting() {
        let s = settings();
        for (command, expected_mode) in [
            (
                DbusCommand::RecordRegion {
                    include_pointer: TriBool::UseSetting,
                },
                RecordingMode::Region,
            ),
            (
                DbusCommand::RecordScreen {
                    include_pointer: TriBool::True,
                },
                RecordingMode::Screen,
            ),
            (
                DbusCommand::RecordWindow {
                    include_pointer: TriBool::False,
                },
                RecordingMode::Window,
            ),
        ] {
            let ResolvedCommand::Record {
                mode,
                include_pointer,
            } = command.resolve(&s)
            else {
                panic!("expected record");
            };
            assert_eq!(mode, expected_mode);
            let expected_pointer = match command {
                DbusCommand::RecordRegion { .. } => false,
                DbusCommand::RecordScreen { .. } => true,
                _ => false,
            };
            assert_eq!(include_pointer, expected_pointer);
        }
    }

    #[test]
    fn introspection_fragment_matches_installed_oracle_plus_startagent() {
        // Oráculo capturado do KDE Spectacle 6.8.4 instalado (nome antigo da
        // interface); normaliza só o nome da interface para o rebrand.
        let oracle_xml = include_str!("../../../fixtures/dbus/spectacle-installed-introspect.xml")
            .replace("org.kde.Spectacle", "org.specrust.SpecRust");
        let start = oracle_xml
            .find("  <interface name=\"org.specrust.SpecRust\">")
            .expect("oracle has org.specrust.SpecRust");
        let rest = &oracle_xml[start..];
        let end = rest.find("  </interface>").expect("closing interface") + "  </interface>".len();
        let oracle_fragment = &rest[..end];
        // ADR-0013 adds StartAgent (no NoReply annotation, matching the
        // published XML), after the 9 adapter methods.
        let expected = oracle_fragment.replace(
            "  </interface>",
            "    <method name=\"StartAgent\">\n    </method>\n  </interface>",
        ) + "\n";
        let ours = SpecRustObject::introspection_fragment(2);
        assert_eq!(ours, expected);
        assert!(ours.contains("org.freedesktop.DBus.Method.NoReply"));
        assert!(ours.contains("name=\"includeWindowDecorations\" type=\"i\""));
    }

    #[test]
    fn open_without_screenshot_and_start_agent_resolve_to_open_action() {
        let s = settings();
        assert_eq!(
            DbusCommand::OpenWithoutScreenshot.resolve(&s),
            ResolvedCommand::OpenWithoutScreenshot
        );
        assert_eq!(
            DbusCommand::StartAgent.resolve(&s),
            ResolvedCommand::OpenWithoutScreenshot
        );
    }

    #[test]
    fn iface_methods_push_commands_in_order() {
        let queue = EventQueue::new();
        let iface = SpecRustIface::new(queue.clone());
        iface.full_screen(-1);
        iface.current_screen(0);
        iface.active_window(-1, 1, 0);
        iface.window_under_cursor(-1, -1, -1);
        iface.rectangular_region(1);
        iface.record_region(-1);
        iface.record_screen(0);
        iface.record_window(1);
        iface.open_without_screenshot();
        iface.start_agent();
        let events = queue.drain();
        assert_eq!(events.len(), 10);
        assert_eq!(
            events[0],
            IpcEvent::Command(DbusCommand::FullScreen {
                include_pointer: TriBool::UseSetting
            })
        );
        assert_eq!(
            events[8],
            IpcEvent::Command(DbusCommand::OpenWithoutScreenshot)
        );
        assert_eq!(events[9], IpcEvent::Command(DbusCommand::StartAgent));
    }
}
