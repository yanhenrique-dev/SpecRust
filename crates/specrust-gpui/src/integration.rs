//! Instalação por usuário da integração com o desktop (sem root):
//! arquivo `.desktop` com todas as ações, ícone, serviço D-Bus do usuário,
//! autostart em segundo plano (`--dbus`) e registro dos atalhos globais no
//! KGlobalAccel. É o plano executado pela tela de instalação/Configurações.

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

use specrust_ipc::{KGlobalAccelClient, parse_dbus_service_file, parse_desktop_entry};

pub const DESKTOP_FILE_NAME: &str = "org.specrust.SpecRust.desktop";
pub const DBUS_SERVICE_FILE_NAME: &str = "org.specrust.SpecRust.service";
pub const ICON_FILE_NAME: &str = "specrust.png";
pub const DESKTOP_TEMPLATE: &str =
    include_str!("../../../packaging/desktop/org.specrust.SpecRust.gpui.desktop");
pub const ICON_BYTES: &[u8] =
    include_bytes!("../../../packaging/icons/hicolor/512x512/apps/specrust.png");

const PROBE_DISABLE_ENV: [&str; 4] = [
    "GPUI_HEADLESS",
    "SPECRUST_MAIN_PROBE_TIMEOUT_MS",
    "SPECRUST_GPUI_PROBE_TIMEOUT_MS",
    "SPECRUST_SKIP_SETUP",
];

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntegrationReport {
    pub command: PathBuf,
    pub files: Vec<PathBuf>,
    pub shortcuts_registered: usize,
    pub warnings: Vec<String>,
    /// Só verdadeiro quando a instalação está consistente e reabrível
    /// (todos os arquivos são do SpecRust e os atalhos foram registrados).
    pub complete: bool,
}

/// Valida o executável/AppImage que deve aparecer no `.desktop` e no autostart.
pub fn validate_command(path: &Path, appimage: Option<&Path>) -> Result<PathBuf, String> {
    let candidate = match appimage {
        Some(appimage) => {
            if !appimage.is_absolute() {
                return Err(format!(
                    "APPIMAGE não é caminho absoluto: {}",
                    appimage.display()
                ));
            }
            appimage.to_path_buf()
        }
        None => path.to_path_buf(),
    };
    if !candidate.is_absolute() {
        return Err(format!(
            "comando de instalação não é caminho absoluto: {}",
            candidate.display()
        ));
    }
    if appimage.is_none() && is_appimage_mount(&candidate) {
        return Err(format!(
            "executável temporário de AppImage sem APPIMAGE definido: {}",
            candidate.display()
        ));
    }
    let metadata = std::fs::metadata(&candidate)
        .map_err(|error| format!("comando inacessível {}: {error}", candidate.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "comando não é arquivo regular: {}",
            candidate.display()
        ));
    }
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o111 == 0 {
        return Err(format!("comando não é executável: {}", candidate.display()));
    }
    // Rejeita caracteres de controle antes de qualquer geração de arquivo.
    desktop_exec_quote(&candidate)?;
    Ok(candidate)
}

fn is_appimage_mount(path: &Path) -> bool {
    path.components().skip(1).any(|component| {
        component
            .as_os_str()
            .to_string_lossy()
            .starts_with(".mount_")
    })
}

/// Executável do processo atual ou do AppImage (`APPIMAGE`).
pub fn installed_command() -> Result<PathBuf, String> {
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let current_exe = std::env::current_exe()
        .map_err(|error| format!("falha ao localizar o executável atual: {error}"))?;
    validate_command(&current_exe, appimage.as_deref())
}

/// Quoting da chave `Exec=` do Desktop Entry Specification (aceita `%` como
/// field code `%%`, rejeita caracteres de controle).
pub fn desktop_exec_quote(path: &Path) -> Result<String, String> {
    let mut quoted = String::from("\"");
    for ch in path.to_string_lossy().chars() {
        if ch.is_control() {
            return Err(format!(
                "caminho contém caractere de controle: {}",
                path.display()
            ));
        }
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
    Ok(quoted)
}

/// Quoting da chave `Exec=` de arquivo `.service` D-Bus: o `dbus-daemon` não
/// interpreta field codes (`%` permanece literal) e não expande `$`/backtick.
pub fn dbus_service_exec_quote(path: &Path) -> Result<String, String> {
    let mut quoted = String::from("\"");
    for ch in path.to_string_lossy().chars() {
        if ch.is_control() {
            return Err(format!(
                "caminho contém caractere de controle: {}",
                path.display()
            ));
        }
        match ch {
            '"' | '\\' => {
                quoted.push('\\');
                quoted.push(ch);
            }
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    Ok(quoted)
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
    format!("[D-BUS Service]\nName=org.specrust.SpecRust\nExec={command} --dbus\n")
}

pub fn render_autostart(command: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=SpecRust\nName[pt_BR]=SpecRust\nComment=Captura de tela e gravação em segundo plano\nExec={command} --dbus\nIcon=specrust\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
    )
}

#[derive(Debug, Clone, Copy)]
enum OwnerCheck {
    Desktop,
    Service,
    Icon,
}

fn is_specrust_owned(bytes: &[u8], check: OwnerCheck) -> bool {
    match check {
        OwnerCheck::Desktop => {
            let text = String::from_utf8_lossy(bytes);
            text.contains("org.specrust.SpecRust") || text.contains("Name=SpecRust")
        }
        OwnerCheck::Service => {
            String::from_utf8_lossy(bytes).contains("Name=org.specrust.SpecRust")
        }
        OwnerCheck::Icon => bytes == ICON_BYTES,
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "specrust".to_string());
    path.with_file_name(format!("{name}.bak"))
}

fn reject_symlink(path: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(format!(
            "destino é symlink, não seguido: {}",
            path.display()
        )),
        Ok(meta) if !meta.is_file() => {
            Err(format!("destino não é arquivo regular: {}", path.display()))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("falha ao inspecionar {}: {error}", path.display())),
    }
}

fn reject_symlink_parent(parent: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(parent) {
        Ok(meta) if meta.file_type().is_symlink() => Err(format!(
            "diretório é symlink, não seguido: {}",
            parent.display()
        )),
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(format!(
            "diretório pai não é diretório: {}",
            parent.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "falha ao inspecionar {}: {error}",
            parent.display()
        )),
    }
}

/// Escrita atômica: `create_new` + modo 0644 + `sync_all` + `rename` no mesmo
/// diretório, sem seguir symlink no destino nem no `.bak`.
fn atomic_write(path: &Path, bytes: &[u8], create_backup: bool) -> Result<AppliedWrite, String> {
    let path = path.to_path_buf();
    reject_symlink(&path)?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("sem diretório pai: {}", path.display()))?;
    reject_symlink_parent(parent)?;
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("falha ao criar {}: {error}", parent.display()))?;

    let previous = match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("falha ao ler {}: {error}", path.display())),
    };

    let mut applied = AppliedWrite {
        path: path.clone(),
        previous,
        backup_path: None,
        backup_previous: None,
    };
    if let Some(previous) = &applied.previous
        && create_backup
    {
        let bak = backup_path(&path);
        applied.backup_previous = match std::fs::read(&bak) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("falha ao ler {}: {error}", bak.display())),
        };
        atomic_write(&bak, previous, false)?;
        applied.backup_path = Some(bak);
    }

    let file_name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "specrust".to_string());
    let tmp = parent.join(format!(
        ".{file_name}.specrust-tmp-{}-{}",
        std::process::id(),
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let write_result = (|| -> std::io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o644);
        let mut file: File = options.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &path)?;
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&tmp);
        if let Some(bak) = &applied.backup_path {
            let _ = restore_or_remove(bak, applied.backup_previous.as_deref());
        }
        return Err(format!("falha ao gravar {}: {error}", path.display()));
    }
    Ok(applied)
}

#[derive(Debug)]
struct AppliedWrite {
    path: PathBuf,
    previous: Option<Vec<u8>>,
    backup_path: Option<PathBuf>,
    backup_previous: Option<Vec<u8>>,
}

fn restore_or_remove(path: &Path, previous: Option<&[u8]>) -> Result<(), String> {
    match previous {
        Some(bytes) => atomic_write(path, bytes, false).map(|_| ()),
        None => match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("falha ao remover {}: {error}", path.display())),
        },
    }
}

fn rollback(writes: &[AppliedWrite]) -> Vec<String> {
    let mut errors = Vec::new();
    for applied in writes.iter().rev() {
        if let Err(error) = restore_or_remove(&applied.path, applied.previous.as_deref()) {
            errors.push(error);
        }
        if let Some(bak) = &applied.backup_path
            && let Err(error) = restore_or_remove(bak, applied.backup_previous.as_deref())
        {
            errors.push(error);
        }
    }
    errors
}

fn write_managed(
    path: &Path,
    bytes: &[u8],
    owner: OwnerCheck,
    applied: &mut Vec<AppliedWrite>,
) -> Result<(), String> {
    let mut result = atomic_write(path, bytes, true)?;
    if let Some(existing) = &result.previous
        && !is_specrust_owned(existing, owner)
    {
        // Arquivo de outro aplicativo: preservar e abortar com rollback.
        let _ = rollback(&[result]);
        return Err(format!(
            "arquivo de outro aplicativo preservado: {}",
            path.display()
        ));
    }
    // Sem arquivo anterior não há o que respaldar.
    if result.previous.is_none()
        && let Some(bak) = result.backup_path.take()
    {
        let _ = std::fs::remove_file(&bak);
        result.backup_previous = None;
    }
    applied.push(result);
    Ok(())
}

/// Executa o plano de integração em diretórios explícitos (testável).
pub fn install_into(
    config_home: &Path,
    data_home: &Path,
    command: &Path,
    register_shortcuts: bool,
    is_wayland: bool,
) -> Result<IntegrationReport, String> {
    let command = validate_command(command, None)?;
    let desktop_exec = desktop_exec_quote(&command)?;
    let dbus_exec = dbus_service_exec_quote(&command)?;

    let desktop_text = render_desktop_file(&desktop_exec);
    let desktop_entry = parse_desktop_entry(&desktop_text)
        .map_err(|error| format!(".desktop gerado inválido: {error}"))?;
    let service_text = render_dbus_service(&dbus_exec);
    parse_dbus_service_file(&service_text)
        .map_err(|error| format!("serviço D-Bus gerado inválido: {error}"))?;
    let autostart_text = render_autostart(&desktop_exec);

    let desktop_path = data_home.join("applications").join(DESKTOP_FILE_NAME);
    let icon_path = data_home
        .join("icons/hicolor/512x512/apps")
        .join(ICON_FILE_NAME);
    let dbus_path = data_home
        .join("dbus-1/services")
        .join(DBUS_SERVICE_FILE_NAME);
    let autostart_path = config_home.join("autostart").join(DESKTOP_FILE_NAME);

    let mut applied = Vec::new();
    let writes = [
        (&desktop_path, desktop_text.as_bytes(), OwnerCheck::Desktop),
        (&icon_path, ICON_BYTES, OwnerCheck::Icon),
        (&dbus_path, service_text.as_bytes(), OwnerCheck::Service),
        (
            &autostart_path,
            autostart_text.as_bytes(),
            OwnerCheck::Desktop,
        ),
    ];
    for (path, bytes, owner) in writes {
        if let Err(error) = write_managed(path, bytes, owner, &mut applied) {
            let rollback_errors = rollback(&applied);
            let mut message = format!("{error} (instalação revertida");
            if !rollback_errors.is_empty() {
                message.push_str("; falhas ao reverter: ");
                message.push_str(&rollback_errors.join("; "));
            }
            message.push(')');
            return Err(message);
        }
    }

    // `DBusActivatable=true` exige o serviço do usuário recém-gravado
    // (sempre presente na lista de arquivos acima).
    debug_assert_eq!(desktop_entry.dbus_activatable, "true");
    let mut report = IntegrationReport {
        command: command.clone(),
        files: vec![desktop_path, icon_path, dbus_path, autostart_path],
        shortcuts_registered: 0,
        warnings: Vec::new(),
        complete: true,
    };

    if register_shortcuts {
        match KGlobalAccelClient::connect() {
            Ok(mut client) => {
                client.set_wayland(is_wayland);
                match client.register_missing_defaults() {
                    Ok(actions) => report.shortcuts_registered = actions.len(),
                    Err(error) => {
                        report
                            .warnings
                            .push(format!("KGlobalAccel indisponível: {error}"));
                        report.complete = false;
                    }
                }
            }
            Err(error) => {
                report
                    .warnings
                    .push(format!("KGlobalAccel indisponível: {error}"));
                report.complete = false;
            }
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

fn user_homes() -> Result<(PathBuf, PathBuf), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| "HOME não definido para instalar a integração".to_string())?;
    Ok((
        xdg_dir("XDG_CONFIG_HOME", &home, ".config"),
        xdg_dir("XDG_DATA_HOME", &home, ".local/share"),
    ))
}

pub fn user_data_home() -> Result<PathBuf, String> {
    Ok(user_homes()?.1)
}

/// Instala no usuário atual (`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`HOME`).
pub fn install() -> Result<IntegrationReport, String> {
    let (config_home, data_home) = user_homes()?;
    let command = installed_command()?;
    let is_wayland = crate::capture::detect_runtime_platform().is_wayland;
    install_into(&config_home, &data_home, &command, true, is_wayland)
}

/// Atualiza caches do desktop/ícone em background, sem falhar a instalação
/// quando as ferramentas estiverem ausentes.
pub fn refresh_desktop_caches(data_home: &Path) -> Vec<String> {
    let apps = data_home
        .join("applications")
        .to_string_lossy()
        .into_owned();
    let icons = data_home
        .join("icons/hicolor")
        .to_string_lossy()
        .into_owned();
    let commands: [(&str, Vec<String>); 3] = [
        ("kbuildsycoca6", Vec::new()),
        ("update-desktop-database", vec![apps]),
        (
            "gtk-update-icon-cache",
            vec!["-f".into(), "-t".into(), icons],
        ),
    ];
    let mut warnings = Vec::new();
    for (program, args) in commands {
        match Command::new(program).args(&args).output() {
            Ok(output) if output.status.success() => {}
            Ok(output) => warnings.push(format!(
                "{program} retornou {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => warnings.push(format!("{program} falhou: {error}")),
        }
    }
    warnings
}

pub fn spawn_cache_refresh(data_home: &Path) {
    let data_home = data_home.to_path_buf();
    std::thread::spawn(move || {
        for warning in refresh_desktop_caches(&data_home) {
            eprintln!("SPECRUST_SETUP_CACHE {warning}");
        }
    });
}

/// Marcador da tela de instalação (fica ao lado do `specrustrc`).
pub fn onboarding_marker_path() -> PathBuf {
    crate::config::config_path().with_extension("onboarding")
}

pub fn mark_onboarding_done() -> Result<(), String> {
    let path = onboarding_marker_path();
    atomic_write(&path, b"done\n", false).map(|_| ())
}

fn onboarding_probe_disabled() -> bool {
    PROBE_DISABLE_ENV
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

/// Setup automático apenas em primeiro uso fresco: nem `specrustrc` nem
/// marcador. Quem já usou o app nunca é forçado ao setup.
pub fn onboarding_needed_with(
    config_path: &Path,
    marker_path: &Path,
    probe_disabled: bool,
) -> bool {
    !probe_disabled && !config_path.exists() && !marker_path.exists()
}

/// Primeira execução interativa (fora de probes/headless) mostra o setup.
pub fn onboarding_needed() -> bool {
    onboarding_needed_with(
        &crate::config::config_path(),
        &onboarding_marker_path(),
        onboarding_probe_disabled(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "specrust-integration-{name}-{}-{}",
            std::process::id(),
            TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn executable(root: &Path, name: &str) -> PathBuf {
        let path = root.join(name);
        std::fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).unwrap();
        }
        path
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
    fn rendered_desktop_file_passes_ipc_parser() {
        let entry =
            parse_desktop_entry(&render_desktop_file("\"/opt/Spec 100%/SpecRust.AppImage\""))
                .unwrap();
        assert_eq!(entry.name, "SpecRust");
        assert_eq!(entry.startup_notify, "false");
        assert_eq!(entry.dbus_activatable, "true");
        assert_eq!(entry.x_dbus_startup_type, "Unique");
        assert_eq!(entry.x_dbus_service_name, "org.specrust.SpecRust");
        assert!(!entry.keywords.is_empty());
        assert!(!entry.x_doc_path.is_empty());
        assert!(DESKTOP_TEMPLATE.contains("StartupWMClass=org.specrust.SpecRust"));
        assert_eq!(entry.actions.len(), 9);
        assert_eq!(entry.desktop_actions.len(), 9);
    }

    #[test]
    fn desktop_exec_quoting_escapes_specials_and_rejects_controls() {
        assert_eq!(
            desktop_exec_quote(Path::new("/tmp/Spec Rust/100% \"x\"")).unwrap(),
            "\"/tmp/Spec Rust/100%% \\\"x\\\"\""
        );
        assert_eq!(
            desktop_exec_quote(Path::new("/tmp/a`b$c\\d")).unwrap(),
            "\"/tmp/a\\`b\\$c\\\\d\""
        );
        for bad in ["/tmp/a\nb", "/tmp/a\rb", "/tmp/a\0b", "/tmp/a\x1bb"] {
            assert!(desktop_exec_quote(Path::new(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn dbus_service_uses_literal_percent_and_quotes_spaces() {
        let command = dbus_service_exec_quote(Path::new("/opt/Spec 100%/SpecRust")).unwrap();
        assert_eq!(command, "\"/opt/Spec 100%/SpecRust\"");
        let text = render_dbus_service(&command);
        assert!(!text.contains("%%"));
        assert!(text.contains("Exec=\"/opt/Spec 100%/SpecRust\" --dbus"));
        let parsed = parse_dbus_service_file(&text).unwrap();
        assert_eq!(parsed.name, "org.specrust.SpecRust");
        assert_eq!(parsed.exec, "\"/opt/Spec 100%/SpecRust\" --dbus");
        assert!(dbus_service_exec_quote(Path::new("/tmp/a\nb")).is_err());
    }

    #[test]
    fn install_into_writes_all_files_with_command() {
        let root = temp_dir("files");
        let config = root.join("config");
        let data = root.join("data");
        let command = executable(&root, "SpecRust");
        let report = install_into(&config, &data, &command, false, true).unwrap();
        assert_eq!(report.files.len(), 4);
        assert_eq!(report.shortcuts_registered, 0);
        assert!(report.complete);
        let desktop =
            std::fs::read_to_string(data.join("applications").join(DESKTOP_FILE_NAME)).unwrap();
        assert!(desktop.contains(&format!("Exec=\"{}\"", command.display())));
        parse_desktop_entry(&desktop).unwrap();
        let autostart =
            std::fs::read_to_string(config.join("autostart").join(DESKTOP_FILE_NAME)).unwrap();
        assert!(autostart.contains(&format!("Exec=\"{}\" --dbus", command.display())));
        let service =
            std::fs::read_to_string(data.join("dbus-1/services").join(DBUS_SERVICE_FILE_NAME))
                .unwrap();
        assert!(service.contains(&format!("Exec=\"{}\" --dbus", command.display())));
        parse_dbus_service_file(&service).unwrap();
        let icon =
            std::fs::read(data.join("icons/hicolor/512x512/apps").join(ICON_FILE_NAME)).unwrap();
        assert_eq!(icon, ICON_BYTES);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_into_rejects_symlink_without_following_and_rolls_back() {
        let root = temp_dir("symlink");
        let config = root.join("config");
        let data = root.join("data");
        let command = executable(&root, "SpecRust");
        let target = root.join("outside-target.desktop");
        std::fs::write(&target, b"sentinela externa").unwrap();
        let desktop = data.join("applications").join(DESKTOP_FILE_NAME);
        std::fs::create_dir_all(desktop.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &desktop).unwrap();

        let error = install_into(&config, &data, &command, false, true).unwrap_err();
        assert!(error.contains("symlink"), "{error}");
        assert_eq!(std::fs::read(&target).unwrap(), b"sentinela externa");
        assert!(!config.join("autostart").join(DESKTOP_FILE_NAME).exists());
        assert!(
            !data
                .join("dbus-1/services")
                .join(DBUS_SERVICE_FILE_NAME)
                .exists()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn install_into_preserves_foreign_file_and_rolls_back_partial_writes() {
        let root = temp_dir("foreign");
        let config = root.join("config");
        let data = root.join("data");
        let command = executable(&root, "SpecRust");
        let autostart = config.join("autostart").join(DESKTOP_FILE_NAME);
        std::fs::create_dir_all(autostart.parent().unwrap()).unwrap();
        std::fs::write(&autostart, b"[Desktop Entry]\nName=OutroApp\n").unwrap();

        let error = install_into(&config, &data, &command, false, true).unwrap_err();
        assert!(error.contains("preservado"), "{error}");
        assert!(error.contains("revertida"), "{error}");
        assert_eq!(
            std::fs::read(&autostart).unwrap(),
            b"[Desktop Entry]\nName=OutroApp\n"
        );
        assert!(!data.join("applications").join(DESKTOP_FILE_NAME).exists());
        assert!(
            !data
                .join("dbus-1/services")
                .join(DBUS_SERVICE_FILE_NAME)
                .exists()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_into_creates_backup_for_existing_specrust_file() {
        let root = temp_dir("backup");
        let config = root.join("config");
        let data = root.join("data");
        let command = executable(&root, "SpecRust");
        install_into(&config, &data, &command, false, true).unwrap();
        let desktop = data.join("applications").join(DESKTOP_FILE_NAME);
        let previous = std::fs::read_to_string(&desktop).unwrap();
        let command2 = executable(&root, "SpecRust2");
        install_into(&config, &data, &command2, false, true).unwrap();
        let bak = backup_path(&desktop);
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), previous);
        assert!(
            std::fs::read_to_string(&desktop)
                .unwrap()
                .contains(&command2.display().to_string())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn validate_command_checks_executable_appimage_and_mount_path() {
        let root = temp_dir("cmd");
        let good = executable(&root, "SpecRust");
        assert_eq!(validate_command(&good, None).unwrap(), good);

        let plain = root.join("nao-executavel");
        std::fs::write(&plain, b"dados").unwrap();
        assert!(validate_command(&plain, None).is_err());

        let appimage = executable(&root, "Spec 100%.AppImage");
        assert_eq!(validate_command(&good, Some(&appimage)).unwrap(), appimage);
        assert!(validate_command(&good, Some(Path::new("relativa.AppImage"))).is_err());

        let mounted = Path::new("/tmp/.mount_SpecRust123/usr/bin/specrust");
        assert!(validate_command(mounted, None).is_err());
        assert!(validate_command(mounted, Some(&appimage)).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn onboarding_needed_only_on_fresh_first_use() {
        let root = temp_dir("onboarding");
        let config = root.join("specrustrc");
        let marker = root.join("specrust.onboarding");

        assert!(onboarding_needed_with(&config, &marker, false));
        assert!(!onboarding_needed_with(&config, &marker, true));

        // Usuário existente v3.1.0: tem specrustrc, nunca teve marcador.
        std::fs::write(&config, b"[General]\n").unwrap();
        assert!(!onboarding_needed_with(&config, &marker, false));

        std::fs::remove_file(&config).unwrap();
        std::fs::write(&marker, b"done\n").unwrap();
        assert!(!onboarding_needed_with(&config, &marker, false));
        let _ = std::fs::remove_dir_all(&root);
    }
}
