//! Instalação por usuário da integração com o desktop (sem root):
//! arquivo `.desktop` com todas as ações, ícone, serviço D-Bus do usuário,
//! autostart em segundo plano (`--dbus`) e registro dos atalhos globais no
//! KGlobalAccel. É o plano executado pela tela de instalação/Configurações.

use std::path::{Path, PathBuf};

use specrust_ipc::KGlobalAccelClient;

pub const DESKTOP_FILE_NAME: &str = "org.specrust.SpecRust.desktop";
pub const DBUS_SERVICE_FILE_NAME: &str = "org.specrust.SpecRust.service";
pub const ICON_FILE_NAME: &str = "specrust.png";
pub const DESKTOP_TEMPLATE: &str = include_str!("../../../packaging/desktop/org.specrust.SpecRust.gpui.desktop");
pub const ICON_BYTES: &[u8] =
    include_bytes!("../../../packaging/icons/hicolor/512x512/apps/specrust.png");

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntegrationReport {
    pub command: PathBuf,
    pub files: Vec<PathBuf>,
    pub shortcuts_registered: usize,
    pub warnings: Vec<String>,
}

/// Executável/AppImage que deve aparecer no `.desktop` e no autostart.
pub fn installed_command() -> PathBuf {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        let path = PathBuf::from(appimage);
        if path.is_absolute() {
            return path;
        }
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("specrust"))
}

/// Quoting da chave `Exec=` do Desktop Entry Specification.
pub fn desktop_exec_quote(path: &Path) -> String {
    let mut quoted = String::from("\"");
    for ch in path.to_string_lossy().chars() {
        match ch {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    quoted
}

pub fn render_desktop_file(command: &str) -> String {
    let mut out = String::with_capacity(DESKTOP_TEMPLATE.len() + command.len() * 10);
    for line in DESKTOP_TEMPLATE.lines() {
        if let Some(rest) = line.strip_prefix("Exec=specrust") {
            out.push_str("Exec=");
            out.push_str(command);
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

pub fn render_dbus_service(command: &str) -> String {
    format!(
        "[D-BUS Service]\nName=org.specrust.SpecRust\nExec={command} --dbus\n"
    )
}

pub fn render_autostart(command: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=SpecRust\nName[pt_BR]=SpecRust\nComment=Captura de tela e gravação em segundo plano\nExec={command} --dbus\nIcon=specrust\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
    )
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("falha ao criar {}: {error}", parent.display()))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("falha ao gravar {}: {error}", path.display()))
}

/// Executa o plano de integração em diretórios explícitos (testável).
pub fn install_into(
    config_home: &Path,
    data_home: &Path,
    command: &Path,
    register_shortcuts: bool,
    is_wayland: bool,
) -> Result<IntegrationReport, String> {
    let exec = desktop_exec_quote(command);
    let desktop_path = data_home.join("applications").join(DESKTOP_FILE_NAME);
    let icon_path = data_home
        .join("icons/hicolor/512x512/apps")
        .join(ICON_FILE_NAME);
    let dbus_path = data_home.join("dbus-1/services").join(DBUS_SERVICE_FILE_NAME);
    let autostart_path = config_home.join("autostart").join(DESKTOP_FILE_NAME);

    write_file(&desktop_path, render_desktop_file(&exec).as_bytes())?;
    write_file(&icon_path, ICON_BYTES)?;
    write_file(&dbus_path, render_dbus_service(&exec).as_bytes())?;
    write_file(&autostart_path, render_autostart(&exec).as_bytes())?;

    let mut report = IntegrationReport {
        command: command.to_path_buf(),
        files: vec![desktop_path, icon_path, dbus_path, autostart_path],
        shortcuts_registered: 0,
        warnings: Vec::new(),
    };
    if register_shortcuts {
        match KGlobalAccelClient::connect() {
            Ok(mut client) => {
                client.set_wayland(is_wayland);
                match client.register_defaults() {
                    Ok(actions) => report.shortcuts_registered = actions.len(),
                    Err(error) => report
                        .warnings
                        .push(format!("KGlobalAccel indisponível: {error}")),
                }
            }
            Err(error) => report
                .warnings
                .push(format!("KGlobalAccel indisponível: {error}")),
        }
    }
    Ok(report)
}

fn xdg_dir(env_name: &str, home: &Path, fallback: &str) -> PathBuf {
    if let Some(value) = std::env::var_os(env_name) {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return path;
        }
    }
    home.join(fallback)
}

/// Instala no usuário atual (`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`HOME`).
pub fn install() -> Result<IntegrationReport, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| "HOME não definido para instalar a integração".to_string())?;
    let config_home = xdg_dir("XDG_CONFIG_HOME", &home, ".config");
    let data_home = xdg_dir("XDG_DATA_HOME", &home, ".local/share");
    let command = installed_command();
    let is_wayland = crate::capture::detect_runtime_platform().is_wayland;
    install_into(&config_home, &data_home, &command, true, is_wayland)
}

/// Marcador da tela de instalação (fica ao lado do `specrustrc`).
pub fn onboarding_marker_path() -> PathBuf {
    crate::config::config_path().with_extension("onboarding")
}

pub fn mark_onboarding_done() -> Result<(), String> {
    let path = onboarding_marker_path();
    write_file(&path, b"done\n")
}

/// Primeira execução interativa (fora de probes/headless) mostra o setup.
pub fn onboarding_needed() -> bool {
    if onboarding_marker_path().exists() {
        return false;
    }
    for disabled in [
        "GPUI_HEADLESS",
        "SPECRUST_MAIN_PROBE_TIMEOUT_MS",
        "SPECRUST_GPUI_PROBE_TIMEOUT_MS",
        "SPECRUST_SKIP_SETUP",
    ] {
        if std::env::var_os(disabled).is_some() {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "specrust-integration-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn desktop_file_includes_all_actions_and_shortcuts() {
        let text = render_desktop_file("\"/tmp/My App/SpecRust 3.1.AppImage\"");
        assert!(text.contains("Exec=\"/tmp/My App/SpecRust 3.1.AppImage\""));
        assert!(text.contains("Actions=FullScreenScreenShot;"));
        assert!(text.contains("RecordScreen;RecordRegion;RecordWindow"));
        assert!(text.contains("X-KDE-Shortcuts=Meta+Shift+Print"));
        assert!(text.contains("X-KDE-Shortcuts=Meta+Alt+R"));
        assert!(text.contains("X-KDE-Shortcuts=Meta+Shift+R,Meta+R"));
        assert!(text.contains("Exec=\"/tmp/My App/SpecRust 3.1.AppImage\" -R region"));
    }

    #[test]
    fn desktop_exec_quoting_escapes_specials() {
        assert_eq!(
            desktop_exec_quote(Path::new("/tmp/Spec Rust/100% \"x\"")),
            "\"/tmp/Spec Rust/100%% \\\"x\\\"\""
        );
    }

    #[test]
    fn install_into_writes_all_files_with_command() {
        let root = temp_dir("files");
        let config = root.join("config");
        let data = root.join("data");
        let command = root.join("bin/SpecRust");
        let report = install_into(&config, &data, &command, false, true).unwrap();
        assert_eq!(report.files.len(), 4);
        assert_eq!(report.shortcuts_registered, 0);
        let desktop = std::fs::read_to_string(
            data.join("applications").join(DESKTOP_FILE_NAME),
        )
        .unwrap();
        assert!(desktop.contains(&format!("Exec=\"{}\"", command.display())));
        let autostart = std::fs::read_to_string(config.join("autostart").join(DESKTOP_FILE_NAME)).unwrap();
        assert!(autostart.contains(&format!("Exec=\"{}\" --dbus", command.display())));
        let service = std::fs::read_to_string(data.join("dbus-1/services").join(DBUS_SERVICE_FILE_NAME)).unwrap();
        assert!(service.contains(&format!("Exec=\"{}\" --dbus", command.display())));
        let icon = std::fs::read(data.join("icons/hicolor/512x512/apps").join(ICON_FILE_NAME)).unwrap();
        assert_eq!(icon, ICON_BYTES);
        let _ = std::fs::remove_dir_all(&root);
    }
}
