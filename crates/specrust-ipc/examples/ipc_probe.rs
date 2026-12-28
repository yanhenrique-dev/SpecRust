//! Probe D-Bus real da F7.2 (rodar sob `dbus-run-session --`):
//! sobe a instância primária `org.specrust.SpecRust`, exercita introspecção,
//! 9 métodos + StartAgent, sinais, encaminhamento KDBusService/FDO,
//! `--new-instance` e o cliente KGlobalAccel contra um serviço fake com o
//! mesmo tráfego observado no oráculo C++ KF6.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use specrust_config::{DefaultLocations, KConfigFile, Settings};
use specrust_domain::{CaptureMode, RecordingMode};
use specrust_ipc::{
    ActionRequest, ActivationRequest, DbusCommand, IpcEvent, KGlobalAccelClient, KeySequence,
    OpenRequest, SHORTCUT_ACTIONS, ServiceHandle, ServiceNames, SpecRustObject, TriBool,
    UNITY_INTERFACE, UNITY_PATH, UNITY_UPDATE_MEMBER, UniqueOutcome, action_id_for,
    effect_for_action_name, emit_unity_launcher_update, forward_activate, forward_activate_action,
    forward_open, parse_pressed_signal, progress_properties, reset_properties,
    start_unique_service, started_properties, stopped_properties,
};
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

#[derive(Default)]
struct Checker {
    pass: u32,
    fail: u32,
}

impl Checker {
    fn check(&mut self, name: &str, condition: bool, detail: impl Into<String>) {
        if condition {
            self.pass += 1;
            println!("IPC_TEST PASS {name}");
        } else {
            self.fail += 1;
            println!("IPC_TEST FAIL {name} detail={}", detail.into());
        }
    }
}

fn name_has_owner(conn: &Connection, name: &str) -> Result<bool, String> {
    let reply = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &(name.to_string(),),
        )
        .map_err(|e| e.to_string())?;
    let (has_owner,): (bool,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(has_owner)
}

fn introspect(conn: &Connection, destination: &str, path: &str) -> Result<String, String> {
    let reply = conn
        .call_method(
            Some(destination),
            path,
            Some("org.freedesktop.DBus.Introspectable"),
            "Introspect",
            &(),
        )
        .map_err(|e| e.to_string())?;
    let (xml,): (String,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(xml)
}

fn adapter_settings() -> Settings {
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

fn expected_effect(action: &str) -> specrust_ipc::ShortcutEffect {
    match action {
        "FullScreenScreenShot" => specrust_ipc::ShortcutEffect::Capture(CaptureMode::AllScreens),
        "CurrentMonitorScreenShot" => {
            specrust_ipc::ShortcutEffect::Capture(CaptureMode::CurrentScreen)
        }
        "ActiveWindowScreenShot" => {
            specrust_ipc::ShortcutEffect::Capture(CaptureMode::ActiveWindow)
        }
        "WindowUnderCursorScreenShot" => {
            specrust_ipc::ShortcutEffect::Capture(CaptureMode::WindowUnderCursor)
        }
        "RectangularRegionScreenShot" => {
            specrust_ipc::ShortcutEffect::Capture(CaptureMode::RectangularRegion)
        }
        "RecordRegion" => specrust_ipc::ShortcutEffect::Record(RecordingMode::Region),
        "RecordScreen" => specrust_ipc::ShortcutEffect::Record(RecordingMode::Screen),
        "RecordWindow" => specrust_ipc::ShortcutEffect::Record(RecordingMode::Window),
        "OpenWithoutScreenshot" => specrust_ipc::ShortcutEffect::OpenWithoutScreenshot,
        other => panic!("unexpected desktop action {other}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
struct SetShortcutCall {
    action_id: Vec<String>,
    keys: Vec<(Vec<i32>,)>,
    flags: u32,
}

struct FakeKgaState {
    active: HashMap<Vec<String>, Vec<(Vec<i32>,)>>,
    defaults: HashMap<Vec<String>, Vec<(Vec<i32>,)>>,
    do_registers: Vec<Vec<String>>,
    set_calls: Vec<SetShortcutCall>,
    get_components: Vec<String>,
    shortcut_names: Vec<String>,
    shortcut_names_calls: u32,
    invoked: Vec<String>,
}

impl Default for FakeKgaState {
    fn default() -> Self {
        Self {
            active: HashMap::new(),
            defaults: HashMap::new(),
            do_registers: Vec::new(),
            set_calls: Vec::new(),
            get_components: Vec::new(),
            shortcut_names: SHORTCUT_ACTIONS
                .iter()
                .map(|action| action.internal_name.to_string())
                .collect(),
            shortcut_names_calls: 0,
            invoked: Vec::new(),
        }
    }
}

#[derive(Clone)]
struct FakeKga {
    state: Arc<Mutex<FakeKgaState>>,
}

#[zbus::interface(name = "org.kde.KGlobalAccel")]
impl FakeKga {
    #[zbus(name = "doRegister")]
    fn do_register(&self, action_id: Vec<String>) {
        self.state.lock().unwrap().do_registers.push(action_id);
    }

    #[zbus(name = "setShortcutKeys")]
    fn set_shortcut_keys(
        &self,
        action_id: Vec<String>,
        keys: Vec<(Vec<i32>,)>,
        flags: u32,
    ) -> Vec<(Vec<i32>,)> {
        let mut state = self.state.lock().unwrap();
        state.set_calls.push(SetShortcutCall {
            action_id: action_id.clone(),
            keys: keys.clone(),
            flags,
        });
        if flags & 8 != 0 {
            state.defaults.insert(action_id, keys.clone());
        } else {
            state.active.insert(action_id, keys.clone());
        }
        keys
    }

    #[zbus(name = "getComponent")]
    fn get_component(&self, component_unique: String) -> OwnedObjectPath {
        self.state
            .lock()
            .unwrap()
            .get_components
            .push(component_unique);
        OwnedObjectPath::try_from("/component/org_specrust_SpecRust_desktop").unwrap()
    }

    #[zbus(name = "shortcutKeys")]
    fn shortcut_keys(&self, action_id: Vec<String>) -> Vec<(Vec<i32>,)> {
        self.state
            .lock()
            .unwrap()
            .active
            .get(&action_id)
            .cloned()
            .unwrap_or_default()
    }

    #[zbus(name = "defaultShortcutKeys")]
    fn default_shortcut_keys(&self, action_id: Vec<String>) -> Vec<(Vec<i32>,)> {
        self.state
            .lock()
            .unwrap()
            .defaults
            .get(&action_id)
            .cloned()
            .unwrap_or_default()
    }
}

#[derive(Clone)]
struct FakeComponent {
    state: Arc<Mutex<FakeKgaState>>,
}

#[zbus::interface(name = "org.kde.kglobalaccel.Component")]
impl FakeComponent {
    #[zbus(name = "shortcutNames")]
    fn shortcut_names(&self) -> Vec<String> {
        let mut state = self.state.lock().unwrap();
        state.shortcut_names_calls += 1;
        state.shortcut_names.clone()
    }

    #[zbus(name = "invokeShortcut")]
    fn invoke_shortcut(&self, action_name: String) {
        self.state.lock().unwrap().invoked.push(action_name);
    }
}

fn run(c: &mut Checker) -> Result<(), String> {
    let names = ServiceNames::default();
    let handle: ServiceHandle = match start_unique_service(
        &names,
        false,
        &["specrust".to_string(), "--dbus".to_string()],
        "/tmp",
    )
    .map_err(|e| format!("start primary: {e}"))?
    {
        UniqueOutcome::Primary(handle) => handle,
        UniqueOutcome::Forwarded { exit_status } => {
            return Err(format!(
                "first instance was forwarded with status {exit_status}"
            ));
        }
        UniqueOutcome::Independent => return Err("unexpected independent outcome".into()),
    };
    let conn = handle.connection();

    let unique_owner = name_has_owner(conn, "org.specrust.SpecRust")?;
    let public_owner = name_has_owner(conn, "org.specrust.SpecRust")?;
    c.check(
        "primary_owns_unique_and_public_names",
        unique_owner && public_owner && handle.names() == &names,
        format!(
            "unique={unique_owner} public={public_owner} names={:?}",
            handle.names()
        ),
    );

    // Introspection via the public alias matches the installed C++ oracle
    // plus StartAgent (ADR-0013).
    let root_xml = introspect(conn, "org.specrust.SpecRust", "/")?;
    let expected_fragment = SpecRustObject::introspection_fragment(2);
    let has_main_app = root_xml.contains("<node name=\"MainApplication\"")
        || root_xml.contains("<node name=\"MainApplication/\">");
    let has_expected = root_xml.contains(&expected_fragment);
    c.check(
        "introspection_root_matches_adapter_plus_startagent",
        has_expected && has_main_app,
        format!(
            "fragment={has_expected} main_app_node={has_main_app} has_name={}",
            root_xml.contains("MainApplication")
        ),
    );

    let main_xml = introspect(conn, "org.specrust.SpecRust", "/MainApplication")?;
    let has_kdbus = main_xml.contains("<interface name=\"org.kde.KDBusService\">")
        && main_xml.contains("name=\"CommandLine\"");
    let has_fdo = main_xml.contains("<interface name=\"org.freedesktop.Application\">")
        && main_xml.contains("name=\"ActivateAction\"");
    c.check(
        "introspection_main_application_has_kdbus_and_fdo",
        has_kdbus && has_fdo,
        format!("kdbus={has_kdbus} fdo={has_fdo}"),
    );

    // All 9 Q_NOREPLY adapter methods + StartAgent, with -1/0/1 ints.
    let mut empty_replies = true;
    let mut call_and_check_empty = |method: &str| -> Result<(), String> {
        let reply = match method {
            "FullScreen" | "CurrentScreen" | "RectangularRegion" | "RecordRegion"
            | "RecordScreen" | "RecordWindow" => conn
                .call_method(
                    Some("org.specrust.SpecRust"),
                    "/",
                    Some("org.specrust.SpecRust"),
                    method,
                    &(-1i32,),
                )
                .map_err(|e| format!("{method}: {e}"))?,
            "ActiveWindow" | "WindowUnderCursor" => conn
                .call_method(
                    Some("org.specrust.SpecRust"),
                    "/",
                    Some("org.specrust.SpecRust"),
                    method,
                    &(-1i32, 1i32, 0i32),
                )
                .map_err(|e| format!("{method}: {e}"))?,
            "OpenWithoutScreenshot" | "StartAgent" => conn
                .call_method(
                    Some("org.specrust.SpecRust"),
                    "/",
                    Some("org.specrust.SpecRust"),
                    method,
                    &(),
                )
                .map_err(|e| format!("{method}: {e}"))?,
            other => return Err(format!("unknown method {other}")),
        };
        if !reply.body().is_empty() {
            empty_replies = false;
        }
        Ok(())
    };
    for method in [
        "FullScreen",
        "CurrentScreen",
        "ActiveWindow",
        "WindowUnderCursor",
        "RectangularRegion",
        "RecordRegion",
        "RecordScreen",
        "RecordWindow",
        "OpenWithoutScreenshot",
        "StartAgent",
    ] {
        call_and_check_empty(method)?;
    }
    let events = handle.events().drain();
    let expected_commands = vec![
        IpcEvent::Command(DbusCommand::FullScreen {
            include_pointer: TriBool::UseSetting,
        }),
        IpcEvent::Command(DbusCommand::CurrentScreen {
            include_pointer: TriBool::UseSetting,
        }),
        IpcEvent::Command(DbusCommand::ActiveWindow {
            include_decorations: TriBool::UseSetting,
            include_pointer: TriBool::True,
            include_shadow: TriBool::False,
        }),
        IpcEvent::Command(DbusCommand::WindowUnderCursor {
            include_decorations: TriBool::UseSetting,
            include_pointer: TriBool::True,
            include_shadow: TriBool::False,
        }),
        IpcEvent::Command(DbusCommand::RectangularRegion {
            include_pointer: TriBool::UseSetting,
        }),
        IpcEvent::Command(DbusCommand::RecordRegion {
            include_pointer: TriBool::UseSetting,
        }),
        IpcEvent::Command(DbusCommand::RecordScreen {
            include_pointer: TriBool::UseSetting,
        }),
        IpcEvent::Command(DbusCommand::RecordWindow {
            include_pointer: TriBool::UseSetting,
        }),
        IpcEvent::Command(DbusCommand::OpenWithoutScreenshot),
        IpcEvent::Command(DbusCommand::StartAgent),
    ];
    c.check(
        "all_adapter_methods_queue_expected_commands_without_reply_body",
        empty_replies && events == expected_commands,
        format!("empty_replies={empty_replies} events={events:?}"),
    );

    // Tri-state resolution against settings (pointer=true, decorations=false,
    // shadow=true, video pointer=false).
    let settings = adapter_settings();
    let resolved: Vec<_> = expected_commands
        .iter()
        .map(|event| match event {
            IpcEvent::Command(command) => command.resolve(&settings),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    let resolved_ok = resolved.len() == 10
        && resolved[0]
            == specrust_ipc::ResolvedCommand::Capture {
                mode: CaptureMode::AllScreens,
                include_pointer: true,
                include_decorations: true,
                include_shadow: true,
            }
        && resolved[2]
            == specrust_ipc::ResolvedCommand::Capture {
                mode: CaptureMode::ActiveWindow,
                include_pointer: true,
                include_decorations: false,
                include_shadow: false,
            }
        && resolved[4]
            == specrust_ipc::ResolvedCommand::Capture {
                mode: CaptureMode::RectangularRegion,
                include_pointer: true,
                include_decorations: false,
                include_shadow: true,
            }
        && resolved[5]
            == specrust_ipc::ResolvedCommand::Record {
                mode: RecordingMode::Region,
                include_pointer: false,
            }
        && resolved[9] == specrust_ipc::ResolvedCommand::OpenWithoutScreenshot;
    c.check(
        "tristate_resolution_against_settings",
        resolved_ok,
        format!("resolved={resolved:?}"),
    );

    // Signals: create iterator first, then emit all 4.
    let proxy =
        zbus::blocking::Proxy::new(conn, "org.specrust.SpecRust", "/", "org.specrust.SpecRust")
            .map_err(|e| format!("signal proxy: {e}"))?;
    let mut signals = proxy
        .receive_all_signals()
        .map_err(|e| format!("receive signals: {e}"))?;
    handle
        .emit_screenshot_taken("/tmp/shot.png")
        .map_err(|e| e.to_string())?;
    handle
        .emit_screenshot_failed("capture failed")
        .map_err(|e| e.to_string())?;
    handle
        .emit_recording_taken("/tmp/rec.webm")
        .map_err(|e| e.to_string())?;
    handle
        .emit_recording_failed("recording failed")
        .map_err(|e| e.to_string())?;
    let mut received = Vec::new();
    for _ in 0..4 {
        let msg = signals
            .next()
            .ok_or_else(|| "signal stream ended".to_string())?;
        let member = msg
            .header()
            .member()
            .map(|m| m.to_string())
            .unwrap_or_default();
        let (arg,): (String,) = msg.body().deserialize().map_err(|e| e.to_string())?;
        received.push((member, arg));
    }
    let expected_signals = vec![
        ("ScreenshotTaken".to_string(), "/tmp/shot.png".to_string()),
        ("ScreenshotFailed".to_string(), "capture failed".to_string()),
        ("RecordingTaken".to_string(), "/tmp/rec.webm".to_string()),
        (
            "RecordingFailed".to_string(),
            "recording failed".to_string(),
        ),
    ];
    c.check(
        "signals_emit_names_and_arguments",
        received == expected_signals,
        format!("received={received:?}"),
    );

    // Unity Launcher progress updates (SYS-15): reset/start/progress/stop.
    let unity_conn = Connection::session().map_err(|e| format!("unity observer: {e}"))?;
    let unity_rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(UNITY_INTERFACE)
        .map_err(|e| format!("unity rule interface: {e}"))?
        .member(UNITY_UPDATE_MEMBER)
        .map_err(|e| format!("unity rule member: {e}"))?
        .path(UNITY_PATH)
        .map_err(|e| format!("unity rule path: {e}"))?
        .build();
    let mut unity_updates =
        zbus::blocking::MessageIterator::for_match_rule(unity_rule, &unity_conn, Some(16))
            .map_err(|e| format!("unity iterator: {e}"))?;
    emit_unity_launcher_update(conn, "org.specrust.SpecRust", &reset_properties())
        .map_err(|e| e.to_string())?;
    emit_unity_launcher_update(conn, "org.specrust.SpecRust", &started_properties())
        .map_err(|e| e.to_string())?;
    emit_unity_launcher_update(conn, "org.specrust.SpecRust", &progress_properties(0.25))
        .map_err(|e| e.to_string())?;
    emit_unity_launcher_update(conn, "org.specrust.SpecRust", &stopped_properties())
        .map_err(|e| e.to_string())?;
    let mut unity_received = Vec::new();
    for _ in 0..4 {
        let msg = unity_updates
            .next()
            .ok_or_else(|| "unity signal stream ended".to_string())?
            .map_err(|e| format!("unity signal: {e}"))?;
        let member = msg
            .header()
            .member()
            .map(|m| m.to_string())
            .unwrap_or_default();
        let (entry, properties): (String, HashMap<String, OwnedValue>) =
            msg.body().deserialize().map_err(|e| e.to_string())?;
        unity_received.push((member, entry, properties));
    }
    let expected_unity = vec![
        (
            "Update".to_string(),
            "org.specrust.SpecRust".to_string(),
            reset_properties(),
        ),
        (
            "Update".to_string(),
            "org.specrust.SpecRust".to_string(),
            started_properties(),
        ),
        (
            "Update".to_string(),
            "org.specrust.SpecRust".to_string(),
            progress_properties(0.25),
        ),
        (
            "Update".to_string(),
            "org.specrust.SpecRust".to_string(),
            stopped_properties(),
        ),
    ];
    c.check(
        "unity_launcher_update_signals_match_cpp",
        unity_received == expected_unity,
        format!("received={unity_received:?}"),
    );

    // Duplicate instance forwards CommandLine to primary and returns status.
    let forwarded = start_unique_service(
        &names,
        false,
        &["specrust".to_string(), "-r".to_string()],
        "/tmp/work",
    )
    .map_err(|e| format!("forward: {e}"))?;
    let forwarded_ok = matches!(forwarded, UniqueOutcome::Forwarded { exit_status: 0 });
    let outcome_tag = match &forwarded {
        UniqueOutcome::Forwarded { exit_status } => format!("forwarded({exit_status})"),
        UniqueOutcome::Primary(_) => "primary".to_string(),
        UniqueOutcome::Independent => "independent".to_string(),
    };
    let events = handle.events().drain();
    let activation_ok = events.len() == 1
        && matches!(
            &events[0],
            IpcEvent::Activation(ActivationRequest {
                arguments,
                working_directory,
                platform_data,
            }) if arguments == &vec!["specrust".to_string(), "-r".to_string()]
                && working_directory == "/tmp/work"
                && platform_data.is_empty()
        );
    c.check(
        "duplicate_instance_forwards_command_line_and_exit_status",
        forwarded_ok && activation_ok,
        format!("outcome={outcome_tag} events={events:?}"),
    );

    // --new-instance is independent and does not touch the primary.
    let independent = start_unique_service(&names, true, &["specrust".to_string()], "/tmp")
        .map_err(|e| format!("new instance: {e}"))?;
    let independent_ok = matches!(independent, UniqueOutcome::Independent);
    let no_events = handle.events().drain().is_empty();
    c.check(
        "new_instance_is_independent_and_skips_bus_registration",
        independent_ok && no_events,
        format!("independent={independent_ok} primary_untouched={no_events}"),
    );

    // org.freedesktop.Application.Activate through the unique bus name.
    forward_activate("org.specrust.SpecRust").map_err(|e| format!("activate: {e}"))?;
    let events = handle.events().drain();
    let activate_ok = events.len() == 1
        && matches!(
            &events[0],
            IpcEvent::Activation(ActivationRequest {
                arguments,
                working_directory,
                ..
            }) if arguments.is_empty() && working_directory.is_empty()
        );
    c.check(
        "fdo_activate_forwards_activation_event",
        activate_ok,
        format!("events={events:?}"),
    );

    // All 9 desktop actions via org.freedesktop.Application.ActivateAction.
    let mut all_actions_ok = true;
    let mut action_detail = String::new();
    for (action, _cli_args) in specrust_ipc::desktop_action_cli_args() {
        forward_activate_action("org.specrust.SpecRust", action, &[])
            .map_err(|e| format!("activate action {action}: {e}"))?;
        let events = handle.events().drain();
        let event_ok = events.len() == 1
            && matches!(
                &events[0],
                IpcEvent::Action(ActionRequest {
                    action_name,
                    parameter,
                    platform_data,
                }) if action_name == action && parameter.is_empty() && platform_data.is_empty()
            );
        let effect_ok = effect_for_action_name(action, false, None) == expected_effect(action);
        if !(event_ok && effect_ok) {
            all_actions_ok = false;
            action_detail =
                format!("{action}: event_ok={event_ok} effect_ok={effect_ok} events={events:?}");
            break;
        }
    }
    c.check(
        "fdo_activate_action_forwards_all_9_desktop_actions_and_effects",
        all_actions_ok,
        action_detail,
    );
    // Preserve the av parameter payload for an action with parameters.
    forward_activate_action(
        "org.specrust.SpecRust",
        "WindowUnderCursorScreenShot",
        &[OwnedValue::from(42i32)],
    )
    .map_err(|e| format!("activate action parameter: {e}"))?;
    let parameter_events = handle.events().drain();
    let parameter_ok = parameter_events.len() == 1
        && matches!(
            &parameter_events[0],
            IpcEvent::Action(ActionRequest {
                action_name,
                parameter,
                ..
            }) if action_name == "WindowUnderCursorScreenShot"
                && parameter == &vec![OwnedValue::from(42i32)]
        );
    c.check(
        "fdo_activate_action_preserves_av_parameter",
        parameter_ok,
        format!("events={parameter_events:?}"),
    );

    // org.freedesktop.Application.Open through the public alias.
    forward_open("org.specrust.SpecRust", &["file:///tmp/a.png".to_string()])
        .map_err(|e| format!("open: {e}"))?;
    let events = handle.events().drain();
    let open_ok = events.len() == 1
        && matches!(
            &events[0],
            IpcEvent::OpenRequest(OpenRequest { uris, .. })
                if uris == &vec!["file:///tmp/a.png".to_string()]
        );
    c.check(
        "fdo_open_forwards_open_request",
        open_ok,
        format!("events={events:?}"),
    );

    // -- KGlobalAccel client against a fake org.kde.kglobalaccel service.
    let kga_state = Arc::new(Mutex::new(FakeKgaState::default()));
    let kga_conn = zbus::blocking::connection::Builder::session()
        .map_err(|e| format!("kga builder: {e}"))?
        .serve_at(
            "/kglobalaccel",
            FakeKga {
                state: kga_state.clone(),
            },
        )
        .map_err(|e| format!("serve kga: {e}"))?
        .serve_at(
            "/component/org_specrust_SpecRust_desktop",
            FakeComponent {
                state: kga_state.clone(),
            },
        )
        .map_err(|e| format!("serve component: {e}"))?
        .name("org.kde.kglobalaccel")
        .map_err(|e| format!("name kga: {e}"))?
        .build()
        .map_err(|e| format!("build kga: {e}"))?;

    let client = KGlobalAccelClient::connect().map_err(|e| format!("kga client: {e}"))?;
    let registered = client
        .register_defaults()
        .map_err(|e| format!("register defaults: {e}"))?;
    let registered_all = registered.len() == 10;
    {
        let state = kga_state.lock().unwrap();
        let expected_ids: Vec<Vec<String>> = SHORTCUT_ACTIONS
            .iter()
            .map(|action| action_id_for(action.id, false))
            .collect();
        let do_register_ok = state.do_registers == expected_ids;
        let get_component_ok = state.get_components.len() == 10
            && state
                .get_components
                .iter()
                .all(|c| c == "org.specrust.SpecRust.desktop");
        let flags: Vec<u32> = state.set_calls.iter().map(|call| call.flags).collect();
        let mut expected_flags = Vec::new();
        for _ in 0..10 {
            expected_flags.push(0);
            expected_flags.push(8);
        }
        let flags_ok = flags == expected_flags;
        let call_pairs_ok = state.set_calls.len() == 20
            && state.set_calls.chunks(2).enumerate().all(|(index, pair)| {
                pair[0].action_id == expected_ids[index]
                    && pair[1].action_id == expected_ids[index]
                    && pair[0].keys == pair[1].keys
            });
        c.check(
            "kglobalaccel_register_defaults_matches_cpp_oracle_traffic",
            registered_all && do_register_ok && get_component_ok && flags_ok && call_pairs_ok,
            format!(
                "registered={} do_register={do_register_ok} get_component={get_component_ok} flags={flags_ok} pairs={call_pairs_ok}",
                registered.len()
            ),
        );

        // Exact actionId + 4-int key encoding observed from the C++ KF6 oracle.
        let record_region_id = vec![
            "org.specrust.SpecRust.desktop".to_string(),
            "RecordRegion".to_string(),
            "specrust".to_string(),
            "Start/Stop Region Recording".to_string(),
        ];
        let record_region_calls: Vec<&SetShortcutCall> = state
            .set_calls
            .iter()
            .filter(|call| call.action_id == record_region_id)
            .collect();
        let expected_keys = vec![(vec![301_989_970, 0, 0, 0],), (vec![268_435_538, 0, 0, 0],)];
        let record_region_ok = record_region_calls.len() == 2
            && record_region_calls
                .iter()
                .all(|call| call.keys == expected_keys);
        let print_id = action_id_for(specrust_ipc::ShortcutActionId::Launch, false);
        let launch_call = state
            .set_calls
            .iter()
            .find(|call| call.action_id == print_id && call.flags == 0);
        let launch_keys_ok = launch_call.is_some_and(|call| {
            call.keys
                == vec![
                    (KeySequence::parse("Print").unwrap().to_dbus_array(),),
                    (KeySequence::parse("Meta+Shift+S").unwrap().to_dbus_array(),),
                ]
        });
        let empty_current = action_id_for(specrust_ipc::ShortcutActionId::CurrentMonitor, false);
        let empty_open =
            action_id_for(specrust_ipc::ShortcutActionId::OpenWithoutScreenshot, false);
        let empty_ok =
            state.set_calls.iter().any(|call| {
                call.action_id == empty_current && call.keys.is_empty() && call.flags == 0
            }) && state.set_calls.iter().any(|call| {
                call.action_id == empty_open && call.keys.is_empty() && call.flags == 0
            });
        c.check(
            "kglobalaccel_actionid_and_wire_keys_match_cpp_oracle",
            record_region_ok && launch_keys_ok && empty_ok,
            format!("record_region={record_region_ok} launch={launch_keys_ok} empty={empty_ok}"),
        );
    }

    let component_path = client
        .get_component()
        .map_err(|e| format!("get component: {e}"))?;
    let names_from_component = client
        .shortcut_names()
        .map_err(|e| format!("shortcut names: {e}"))?;
    client
        .invoke_shortcut("RecordScreen")
        .map_err(|e| format!("invoke shortcut: {e}"))?;
    let record_region_keys = client
        .read_shortcut_keys(specrust_ipc::ShortcutActionId::RecordRegion)
        .map_err(|e| format!("read shortcut keys: {e}"))?;
    let full_defaults = client
        .read_default_shortcut_keys(specrust_ipc::ShortcutActionId::FullScreen)
        .map_err(|e| format!("read defaults: {e}"))?;
    let currents = client
        .read_current_shortcuts()
        .map_err(|e| format!("read current shortcuts: {e}"))?;
    let read_ok = component_path == "/component/org_specrust_SpecRust_desktop"
        && names_from_component.len() == 10
        && names_from_component.iter().any(|n| n == "_launch")
        && record_region_keys
            == vec![
                KeySequence::parse("Meta+Shift+R").unwrap(),
                KeySequence::parse("Meta+R").unwrap(),
            ]
        && full_defaults == vec![KeySequence::parse("Shift+Print").unwrap()]
        && currents.len() == 10;
    let invoked_ok = kga_state.lock().unwrap().invoked == vec!["RecordScreen".to_string()];
    c.check(
        "kglobalaccel_reads_current_defaults_names_and_component",
        read_ok && invoked_ok,
        format!(
            "path={component_path} names={} record_region={record_region_keys:?} defaults={full_defaults:?} currents={} invoked_ok={invoked_ok}",
            names_from_component.len(),
            currents.len()
        ),
    );

    let wayland_client = KGlobalAccelClient::connect()
        .map_err(|e| format!("wayland kga client: {e}"))?
        .with_wayland(true);
    wayland_client
        .register_defaults()
        .map_err(|e| format!("wayland register defaults: {e}"))?;
    let wayland_id = action_id_for(specrust_ipc::ShortcutActionId::WindowUnderCursor, true);
    let wayland_ok = {
        let state = kga_state.lock().unwrap();
        state.do_registers.len() == 20 && state.do_registers.iter().any(|id| id == &wayland_id)
    };
    let wayland_keys = wayland_client
        .read_shortcut_keys(specrust_ipc::ShortcutActionId::WindowUnderCursor)
        .map_err(|e| format!("wayland read keys: {e}"))?;
    let wayland_ok = wayland_ok
        && wayland_id[3] == "Capture Selected Window"
        && wayland_keys == vec![KeySequence::parse("Meta+Ctrl+Print").unwrap()];
    c.check(
        "kglobalaccel_wayland_label_in_action_id_and_reads",
        wayland_ok,
        format!("wayland_id={wayland_id:?} keys={wayland_keys:?}"),
    );

    let mut pressed = client
        .pressed_iterator()
        .map_err(|e| format!("pressed iterator: {e}"))?;
    let mut pressed_ok = true;
    let mut pressed_detail = String::new();
    let pressed_cases = [
        ("RecordScreen", false, Some(RecordingMode::Screen)),
        ("RecordRegion", true, None),
        ("WindowUnderCursorScreenShot", false, None),
    ];
    for (action, is_recording, recording_mode) in pressed_cases {
        kga_conn
            .emit_signal(
                None::<&str>,
                "/component/org_specrust_SpecRust_desktop",
                "org.kde.kglobalaccel.Component",
                "pressed",
                &(action.to_string(), HashMap::<String, OwnedValue>::new()),
            )
            .map_err(|e| format!("emit pressed: {e}"))?;
        let msg = pressed
            .next()
            .ok_or_else(|| "pressed signal stream ended".to_string())?;
        let parsed = parse_pressed_signal(&msg).map_err(|e| format!("parse pressed: {e}"))?;
        let effect = effect_for_action_name(&parsed.action_id, is_recording, recording_mode);
        let expected = if is_recording {
            specrust_ipc::ShortcutEffect::FinishRecording
        } else {
            expected_effect(action)
        };
        if parsed.action_id != action || !parsed.options.is_empty() || effect != expected {
            pressed_ok = false;
            pressed_detail = format!(
                "action={} parsed={:?} effect={effect:?} expected={expected:?}",
                action, parsed
            );
            break;
        }
    }
    c.check(
        "kglobalaccel_pressed_signals_map_to_recording_toggle_effects",
        pressed_ok,
        pressed_detail,
    );

    Ok(())
}

fn main() {
    let mut checker = Checker::default();
    if let Err(error) = run(&mut checker) {
        checker.fail += 1;
        println!("IPC_TEST FAIL fatal detail={error}");
    }
    println!(
        "IPC_TEST_RESULT pass={} fail={}",
        checker.pass, checker.fail
    );
    std::process::exit(if checker.fail == 0 { 0 } else { 1 });
}
