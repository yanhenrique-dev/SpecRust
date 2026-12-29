//! Packaging assets for desktop integration: `.desktop` with the 9 Desktop
//! Actions, D-Bus service file and systemd user unit.
//!
//! The `.desktop.in` template is the translated snapshot file (kept verbatim
//! in `packaging/desktop/`); install-time substitution replaces `@BINDIR@`.
//! Tests parse the assets so metadata drift is caught in CI without needing an
//! install step.

use std::collections::BTreeMap;

use crate::service::IpcError;

pub const DESKTOP_ENTRY_TEMPLATE: &str =
    include_str!("../../../packaging/desktop/org.specrust.SpecRust.desktop.in");
pub const NOTIFYRC_FILE: &str = include_str!("../../../packaging/desktop/specrust.notifyrc");
pub const APPSTREAM_FILE: &str =
    include_str!("../../../packaging/desktop/org.specrust.SpecRust.appdata.xml");
pub const DBUS_SERVICE_FILE: &str =
    include_str!("../../../packaging/dbus/org.specrust.SpecRust.service");
pub const SYSTEMD_SERVICE_TEMPLATE: &str =
    include_str!("../../../packaging/dbus/app-org.specrust.SpecRust.service.in");

pub const DEFAULT_BINDIR: &str = "/usr/bin";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PackagingError {
    #[error("missing section [{0}]")]
    MissingSection(String),
    #[error("missing key [{section}] {key}")]
    MissingKey { section: String, key: String },
    #[error("missing desktop action [{0}]")]
    MissingAction(String),
}

type KeyFile = BTreeMap<(String, String), String>;

fn parse_key_file(text: &str) -> KeyFile {
    let mut entries = BTreeMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = inner.to_string();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            entries.insert(
                (section.clone(), key.trim().to_string()),
                value.trim().to_string(),
            );
        }
    }
    entries
}

fn lookup<'a>(entries: &'a KeyFile, section: &str, key: &str) -> Result<&'a str, PackagingError> {
    entries
        .get(&(section.to_string(), key.to_string()))
        .map(String::as_str)
        .ok_or_else(|| PackagingError::MissingKey {
            section: section.to_string(),
            key: key.to_string(),
        })
}

fn lookup_opt<'a>(entries: &'a KeyFile, section: &str, key: &str) -> Option<&'a str> {
    entries
        .get(&(section.to_string(), key.to_string()))
        .map(String::as_str)
}

/// Replace install-time bindir placeholders.
pub fn materialize(text: &str, bindir: &str) -> String {
    text.replace("${KDE_INSTALL_FULL_BINDIR}", bindir)
        .replace("@BINDIR@", bindir)
}

/// CLI arguments of each `[Desktop Action ...]` section (`Exec` minus the
/// program path), in upstream `Actions=` order.
pub fn desktop_action_cli_args() -> [(&'static str, &'static [&'static str]); 9] {
    [
        ("FullScreenScreenShot", &["-f"]),
        ("CurrentMonitorScreenShot", &["-m"]),
        ("ActiveWindowScreenShot", &["-a"]),
        ("RectangularRegionScreenShot", &["-r"]),
        ("WindowUnderCursorScreenShot", &["-u"]),
        ("RecordRegion", &["-R", "region"]),
        ("RecordScreen", &["-R", "screen"]),
        ("RecordWindow", &["-R", "window"]),
        ("OpenWithoutScreenshot", &["-l"]),
    ]
}

pub fn cli_args_for_action(name: &str) -> Option<&'static [&'static str]> {
    desktop_action_cli_args()
        .iter()
        .find(|(action, _)| *action == name)
        .map(|(_, args)| *args)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopActionEntry {
    pub name: String,
    pub label: String,
    pub exec: String,
    pub shortcuts: Option<String>,
}

impl DesktopActionEntry {
    /// Program path and arguments of `Exec` (whitespace-separated; upstream
    /// desktop actions have no quoted arguments).
    pub fn exec_tokens(&self) -> Vec<&str> {
        self.exec.split_whitespace().collect()
    }

    pub fn exec_args(&self) -> Vec<&str> {
        self.exec_tokens().into_iter().skip(1).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub exec: String,
    pub icon: String,
    pub entry_type: String,
    pub startup_notify: String,
    pub categories: String,
    pub keywords: String,
    pub x_doc_path: String,
    pub actions: Vec<String>,
    pub dbus_activatable: String,
    pub x_dbus_startup_type: String,
    pub x_dbus_service_name: String,
    pub x_kde_shortcuts: String,
    pub desktop_actions: Vec<DesktopActionEntry>,
}

pub fn parse_desktop_entry(text: &str) -> Result<DesktopEntry, PackagingError> {
    const SECTION: &str = "Desktop Entry";
    let entries = parse_key_file(text);
    if !entries.keys().any(|(section, _)| section == SECTION) {
        return Err(PackagingError::MissingSection(SECTION.to_string()));
    }
    let actions: Vec<String> = lookup(&entries, SECTION, "Actions")?
        .split(';')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    let mut desktop_actions = Vec::with_capacity(actions.len());
    for name in &actions {
        let section = format!("Desktop Action {name}");
        if !entries.keys().any(|(s, _)| s == &section) {
            return Err(PackagingError::MissingAction(name.clone()));
        }
        desktop_actions.push(DesktopActionEntry {
            name: name.clone(),
            label: lookup(&entries, &section, "Name")?.to_string(),
            exec: lookup(&entries, &section, "Exec")?.to_string(),
            shortcuts: lookup_opt(&entries, &section, "X-KDE-Shortcuts").map(str::to_string),
        });
    }
    Ok(DesktopEntry {
        name: lookup(&entries, SECTION, "Name")?.to_string(),
        generic_name: lookup(&entries, SECTION, "GenericName")?.to_string(),
        comment: lookup(&entries, SECTION, "Comment")?.to_string(),
        exec: lookup(&entries, SECTION, "Exec")?.to_string(),
        icon: lookup(&entries, SECTION, "Icon")?.to_string(),
        entry_type: lookup(&entries, SECTION, "Type")?.to_string(),
        startup_notify: lookup(&entries, SECTION, "StartupNotify")?.to_string(),
        categories: lookup(&entries, SECTION, "Categories")?.to_string(),
        keywords: lookup(&entries, SECTION, "Keywords")?.to_string(),
        x_doc_path: lookup(&entries, SECTION, "X-DocPath")?.to_string(),
        actions,
        dbus_activatable: lookup(&entries, SECTION, "DBusActivatable")?.to_string(),
        x_dbus_startup_type: lookup(&entries, SECTION, "X-DBUS-StartupType")?.to_string(),
        x_dbus_service_name: lookup(&entries, SECTION, "X-DBUS-ServiceName")?.to_string(),
        x_kde_shortcuts: lookup(&entries, SECTION, "X-KDE-Shortcuts")?.to_string(),
        desktop_actions,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbusServiceFile {
    pub name: String,
    pub exec: String,
    pub systemd_service: Option<String>,
}

pub fn parse_dbus_service_file(text: &str) -> Result<DbusServiceFile, PackagingError> {
    const SECTION: &str = "D-BUS Service";
    let entries = parse_key_file(text);
    if !entries.keys().any(|(section, _)| section == SECTION) {
        return Err(PackagingError::MissingSection(SECTION.to_string()));
    }
    Ok(DbusServiceFile {
        name: lookup(&entries, SECTION, "Name")?.to_string(),
        exec: lookup(&entries, SECTION, "Exec")?.to_string(),
        systemd_service: lookup_opt(&entries, SECTION, "SystemdService").map(str::to_string),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemdServiceFile {
    pub description: String,
    pub exec_start: String,
    pub bus_name: String,
    pub kill_mode: String,
}

pub fn parse_systemd_service_file(text: &str) -> Result<SystemdServiceFile, PackagingError> {
    let entries = parse_key_file(text);
    if !entries.keys().any(|(section, _)| section == "Service") {
        return Err(PackagingError::MissingSection("Service".to_string()));
    }
    Ok(SystemdServiceFile {
        description: lookup(&entries, "Unit", "Description")?.to_string(),
        exec_start: lookup(&entries, "Service", "ExecStart")?.to_string(),
        bus_name: lookup(&entries, "Service", "BusName")?.to_string(),
        kill_mode: lookup(&entries, "Service", "KillMode")?.to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyEvent {
    pub id: String,
    pub name: String,
    pub comment: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyRc {
    pub icon_name: String,
    pub desktop_entry: String,
    pub name: String,
    pub comment: String,
    pub events: Vec<NotifyEvent>,
}

/// Notification event order from `specrust.notifyrc`.
pub const NOTIFY_EVENT_IDS: [&str; 5] = [
    "newScreenshotSaved",
    "recordingStarted",
    "recordingSaveInProgress",
    "recordingSaved",
    "ocrTextExtracted",
];

pub fn parse_notifyrc(text: &str) -> Result<NotifyRc, PackagingError> {
    const GLOBAL: &str = "Global";
    let entries = parse_key_file(text);
    if !entries.keys().any(|(section, _)| section == GLOBAL) {
        return Err(PackagingError::MissingSection(GLOBAL.to_string()));
    }
    let mut events = Vec::with_capacity(NOTIFY_EVENT_IDS.len());
    for id in NOTIFY_EVENT_IDS {
        let section = format!("Event/{id}");
        if !entries.keys().any(|(s, _)| s == &section) {
            return Err(PackagingError::MissingSection(section));
        }
        events.push(NotifyEvent {
            id: id.to_string(),
            name: lookup(&entries, &section, "Name")?.to_string(),
            comment: lookup(&entries, &section, "Comment")?.to_string(),
            action: lookup(&entries, &section, "Action")?.to_string(),
        });
    }
    Ok(NotifyRc {
        icon_name: lookup(&entries, GLOBAL, "IconName")?.to_string(),
        desktop_entry: lookup(&entries, GLOBAL, "DesktopEntry")?.to_string(),
        name: lookup(&entries, GLOBAL, "Name")?.to_string(),
        comment: lookup(&entries, GLOBAL, "Comment")?.to_string(),
        events,
    })
}

/// Parse a D-Bus activation request into the event the AppActor consumes later.
pub fn activation_from_desktop_action(action_name: &str) -> Option<&'static [&'static str]> {
    cli_args_for_action(action_name)
}

/// Error conversion helper for consumers that use `?` between IPC and
/// packaging errors without pulling another error crate.
pub fn packaging_error_to_ipc(error: PackagingError) -> IpcError {
    IpcError::Reply(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::{SHORTCUT_ACTIONS, ShortcutActionId, action_by_id};

    fn materialized_desktop() -> DesktopEntry {
        let source = materialize(DESKTOP_ENTRY_TEMPLATE, DEFAULT_BINDIR);
        parse_desktop_entry(&source).expect("desktop entry parses")
    }

    #[test]
    fn desktop_template_matches_snapshot_oracle_fixture() {
        let fixture = include_str!("../../../fixtures/desktop/org.specrust.SpecRust.desktop.in");
        assert_eq!(DESKTOP_ENTRY_TEMPLATE, fixture);
        assert!(DESKTOP_ENTRY_TEMPLATE.contains("Exec=@BINDIR@/specrust -f"));
    }

    #[test]
    fn desktop_metadata_matches_snapshot_requirements() {
        let entry = materialized_desktop();
        assert_eq!(entry.name, "SpecRust");
        assert_eq!(entry.generic_name, "Screenshot Capture Utility");
        assert_eq!(entry.comment, "Take screenshots and screen recordings");
        assert_eq!(entry.exec, "/usr/bin/specrust");
        assert_eq!(entry.icon, "specrust");
        assert_eq!(entry.entry_type, "Application");
        assert_eq!(entry.startup_notify, "false");
        assert_eq!(entry.categories, "Qt;KDE;Utility;");
        assert_eq!(entry.x_doc_path, "specrust/index.html");
        assert!(entry.keywords.contains("snapshot"));
        assert!(entry.keywords.contains("screenshot"));
        assert_eq!(entry.x_kde_shortcuts, "Print,Meta+Shift+S");
        assert_eq!(entry.dbus_activatable, "true");
        assert_eq!(entry.x_dbus_startup_type, "Unique");
        assert_eq!(entry.x_dbus_service_name, "org.specrust.SpecRust");
    }

    #[test]
    fn desktop_actions_match_catalog_names_labels_shortcuts_and_cli_args() {
        let entry = materialized_desktop();
        let expected_actions = [
            "FullScreenScreenShot",
            "CurrentMonitorScreenShot",
            "ActiveWindowScreenShot",
            "RectangularRegionScreenShot",
            "WindowUnderCursorScreenShot",
            "RecordRegion",
            "RecordScreen",
            "RecordWindow",
            "OpenWithoutScreenshot",
        ];
        assert_eq!(entry.actions, expected_actions);
        assert_eq!(entry.desktop_actions.len(), 9);

        let expected_cli = desktop_action_cli_args();
        for action in &entry.desktop_actions {
            let spec = SHORTCUT_ACTIONS
                .iter()
                .find(|spec| spec.desktop_action == Some(action.name.as_str()))
                .expect("desktop action exists in ShortcutActions catalog");
            // Desktop action labels mostly match ShortcutActions' QAction
            // text, except OpenWithoutScreenshot ("Launch without taking a
            // screenshot" in the .desktop vs "Launch SpecRust without
            // capturing" in ShortcutActions.cpp).
            let expected_label = match action.name.as_str() {
                "OpenWithoutScreenshot" => "Launch without taking a screenshot",
                other => action_by_id(
                    SHORTCUT_ACTIONS
                        .iter()
                        .find(|spec| spec.desktop_action == Some(other))
                        .unwrap()
                        .id,
                )
                .label_for(false),
            };
            assert_eq!(action.label, expected_label, "label for {}", action.name);
            if action.name != "OpenWithoutScreenshot" {
                assert_eq!(action.label, spec.label);
            }
            let expected_shortcuts = if spec.default_keys.is_empty() {
                None
            } else {
                Some(spec.default_keys.join(","))
            };
            assert_eq!(
                action.shortcuts.as_deref(),
                expected_shortcuts.as_deref(),
                "shortcuts for {}",
                action.name
            );
            let tokens = action.exec_tokens();
            assert_eq!(tokens.first().copied(), Some("/usr/bin/specrust"));
            let expected_args = cli_args_for_action(&action.name).expect("cli args mapping");
            assert_eq!(action.exec_args(), expected_args.to_vec());
            let expected_cli_args = expected_cli
                .iter()
                .find(|(name, _)| *name == action.name)
                .map(|(_, args)| *args)
                .unwrap();
            assert_eq!(&action.exec_args()[..], expected_cli_args);
        }
    }

    #[test]
    fn current_monitor_and_open_without_screenshot_have_no_shortcuts() {
        let entry = materialized_desktop();
        for name in ["CurrentMonitorScreenShot", "OpenWithoutScreenshot"] {
            let action = entry
                .desktop_actions
                .iter()
                .find(|action| action.name == name)
                .unwrap();
            assert_eq!(action.shortcuts, None);
            let spec = SHORTCUT_ACTIONS
                .iter()
                .find(|spec| spec.desktop_action == Some(name))
                .unwrap();
            assert!(spec.default_keys.is_empty());
        }
    }

    #[test]
    fn desktop_keeps_pt_br_translations_for_entry_and_actions() {
        assert!(
            DESKTOP_ENTRY_TEMPLATE.contains("GenericName[pt_BR]=Utilitário de captura de tela")
        );
        assert!(
            DESKTOP_ENTRY_TEMPLATE.contains("Comment[pt_BR]=Faça capturas de tela e gravações")
        );
        assert!(DESKTOP_ENTRY_TEMPLATE.contains("\nName=SpecRust\n"));
        assert!(DESKTOP_ENTRY_TEMPLATE.contains("Keywords[pt_BR]="));
        assert!(DESKTOP_ENTRY_TEMPLATE.contains("Name[pt_BR]=Capturar toda a área de trabalho"));
        assert!(DESKTOP_ENTRY_TEMPLATE.contains("Name[pt_BR]=Capturar janela sob o cursor"));
        assert!(DESKTOP_ENTRY_TEMPLATE.contains("Name[pt_BR]=Iniciar/Parar a gravação de região"));
        assert!(
            DESKTOP_ENTRY_TEMPLATE.contains("Name[pt_BR]=Iniciar sem fazer uma captura de tela")
        );
    }

    #[test]
    fn notifyrc_matches_fixture_and_has_five_events() {
        let fixture = include_str!("../../../fixtures/desktop/specrust.notifyrc");
        assert_eq!(NOTIFYRC_FILE, fixture);
        let notifyrc = parse_notifyrc(NOTIFYRC_FILE).expect("notifyrc parses");
        assert_eq!(notifyrc.icon_name, "specrust");
        assert_eq!(notifyrc.desktop_entry, "org.specrust.SpecRust");
        assert_eq!(notifyrc.name, "SpecRust");
        assert_eq!(notifyrc.comment, "Screenshot Capture Utility");
        let summary: Vec<(&str, &str, &str, &str)> = notifyrc
            .events
            .iter()
            .map(|event| {
                (
                    event.id.as_str(),
                    event.name.as_str(),
                    event.comment.as_str(),
                    event.action.as_str(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                (
                    "newScreenshotSaved",
                    "New Screenshot Saved",
                    "A new screenshot was captured and saved",
                    "Popup"
                ),
                (
                    "recordingStarted",
                    "Recording Started",
                    "A recording was started",
                    "Popup"
                ),
                (
                    "recordingSaveInProgress",
                    "Saving Recording",
                    "A recording is being saved",
                    "Popup"
                ),
                (
                    "recordingSaved",
                    "Recording Saved",
                    "A recording was captured and saved",
                    "Popup"
                ),
                (
                    "ocrTextExtracted",
                    "Text Extracted",
                    "Text has been extracted from image using OCR",
                    "Popup"
                ),
            ]
        );
    }

    #[test]
    fn notifyrc_keeps_pt_br_translations() {
        for expected in [
            "Name[pt_BR]=Nova captura de tela salva",
            "Comment[pt_BR]=Uma nova imagem foi obtida e salva",
            "Name[pt_BR]=Gravação iniciada",
            "Comment[pt_BR]=Uma gravação foi iniciada",
            "Name[pt_BR]=Salvando a gravação",
            "Comment[pt_BR]=Uma gravação está sendo salva",
            "Name[pt_BR]=Gravação salva",
            "Comment[pt_BR]=Uma nova gravação foi obtida e salva",
            "Name[pt_BR]=Texto extraído",
            "Comment[pt_BR]=O texto foi extraído da imagem usando OCR",
        ] {
            assert!(NOTIFYRC_FILE.contains(expected), "missing {expected}");
        }
    }

    #[test]
    fn appstream_metadata_matches_desktop_and_packaging_contract() {
        for expected in [
            "<id>org.specrust.SpecRust</id>",
            "<name>SpecRust</name>",
            "<summary>Screenshot Capture Utility</summary>",
            "<summary xml:lang=\"pt_BR\">Utilitário de captura de tela</summary>",
            "<launchable type=\"desktop-id\">org.specrust.SpecRust.desktop</launchable>",
            "<project_license>GPL-2.0-or-later</project_license>",
            "<content_rating type=\"oars-1.1\"/>",
            "<release version=\"3.1.0\"",
            "<binary>specrust</binary>",
        ] {
            assert!(APPSTREAM_FILE.contains(expected), "missing {expected}");
        }
        assert!(APPSTREAM_FILE.contains("Faça capturas de tela e gravações"));
        assert!(APPSTREAM_FILE.contains("https://github.com/yanhenrique-dev/SpecRust"));
    }

    #[test]
    fn dbus_service_file_matches_installed_contract() {
        let service = parse_dbus_service_file(DBUS_SERVICE_FILE).unwrap();
        assert_eq!(service.name, "org.specrust.SpecRust");
        assert_eq!(service.exec, "/usr/bin/specrust --dbus");
        assert_eq!(
            service.systemd_service.as_deref(),
            Some("app-org.specrust.SpecRust.service")
        );
    }

    #[test]
    fn systemd_service_template_matches_installed_oracle() {
        let rendered = materialize(SYSTEMD_SERVICE_TEMPLATE, DEFAULT_BINDIR);
        let unit = parse_systemd_service_file(&rendered).unwrap();
        assert_eq!(unit.description, "SpecRust screenshot capture utility");
        assert_eq!(unit.exec_start, "/usr/bin/specrust --dbus");
        assert_eq!(unit.bus_name, "org.specrust.SpecRust");
        assert_eq!(unit.kill_mode, "process");
    }

    #[test]
    fn helper_tables_are_consistent() {
        assert_eq!(desktop_action_cli_args().len(), 9);
        assert_eq!(
            activation_from_desktop_action("RecordRegion"),
            Some(&["-R", "region"][..])
        );
        assert_eq!(activation_from_desktop_action("Nope"), None);
        for action in SHORTCUT_ACTIONS {
            let spec = action_by_id(action.id);
            assert_eq!(spec.internal_name, action.internal_name);
        }
        let id = ShortcutActionId::RecordRegion;
        assert_eq!(action_by_id(id).desktop_action, Some("RecordRegion"));
        let err = packaging_error_to_ipc(PackagingError::MissingAction("X".into()));
        assert!(err.to_string().contains("X"));
    }
}
