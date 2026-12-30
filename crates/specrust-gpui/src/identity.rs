//! Identidade desktop compartilhada: `app_id`, nome e ícone PNG embutido.
//!
//! O `app_id` precisa coincidir com `StartupWMClass`/`X-DBUS-ServiceName` do
//! `.desktop`, com `Hint::DesktopEntry` das notificações e com o overlay de
//! região para que o KDE Plasma associe janela, notificações, taskbar e
//! lançador ao mesmo aplicativo.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_ID: &str = "org.specrust.SpecRust";
pub const APP_NAME: &str = "SpecRust";
pub const ICON_NAME: &str = "specrust";
pub const ICON_FILE_NAME: &str = "specrust.png";

/// PNG RGBA embutido de 128x128 (mesmo arquivo instalado em `hicolor/128x128`).
/// 128x128 é o maior tamanho seguro para a propriedade X11 `_NET_WM_ICON` em
/// uma única requisição (`2 + 128 * 128` cardinais ≈ 64 KiB).
pub const EMBEDDED_ICON_PNG: &[u8] =
    include_bytes!("../../../packaging/icons/hicolor/128x128/apps/specrust.png");
pub const EXPECTED_ICON_SIZE: u32 = 128;

/// Decodifica um PNG para RGBA, validando formato e dimensões.
pub fn decode_app_icon_rgba(png: &[u8]) -> Result<image::RgbaImage, String> {
    let decoded = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|error| format!("ícone PNG embutido inválido: {error}"))?;
    let (width, height) = (decoded.width(), decoded.height());
    if width == 0 || height == 0 {
        return Err("ícone PNG embutido com dimensões inválidas".into());
    }
    Ok(decoded.into_rgba8())
}

/// Ícone RGBA pronto para `WindowOptions::icon`.
pub fn window_icon_rgba() -> Result<image::RgbaImage, String> {
    decode_app_icon_rgba(EMBEDDED_ICON_PNG)
}

/// Diretório absoluto do usuário para o PNG de notificação.
///
/// Em AppImage o ícone fica dentro do AppDir, invisível ao daemon de
/// notificações do host. Gravá-lo em `$XDG_RUNTIME_DIR/specrust` (ou
/// `~/.cache/specrust`) fornece um caminho absoluto legível pelo daemon.
pub fn notification_icon_base() -> Option<PathBuf> {
    if let Some(runtime_dir) = env::var_os("XDG_RUNTIME_DIR") {
        let dir = PathBuf::from(runtime_dir);
        if dir.is_absolute() {
            return Some(dir.join(ICON_NAME));
        }
    }
    let home = env::var_os("HOME").map(PathBuf::from)?;
    if home.is_absolute() {
        return Some(home.join(".cache").join(ICON_NAME));
    }
    None
}

/// Cria `base` componente a componente sem jamais seguir symlink no próprio
/// `base` nem chmodar ancestrais (symlinks legítimos como `/var/run` → `/run`
/// são apenas atravessados).
fn ensure_base_directory(base: &Path) -> Result<(), String> {
    let components: Vec<_> = base.components().collect();
    let mut current = PathBuf::new();
    for (index, component) in components.iter().enumerate() {
        current.push(component.as_os_str());
        let is_final = index + 1 == components.len();
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                let file_type = meta.file_type();
                if file_type.is_symlink() {
                    if is_final {
                        return Err(format!(
                            "diretório de ícone não pode ser symlink: {}",
                            current.display()
                        ));
                    }
                    continue;
                }
                if !file_type.is_dir() {
                    return Err(format!(
                        "caminho de ícone não é diretório: {}",
                        current.display()
                    ));
                }
                if is_final {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&current, fs::Permissions::from_mode(0o700)).map_err(
                            |error| format!("ajustar permissões de {}: {error}", current.display()),
                        )?;
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let mut builder = fs::DirBuilder::new();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    builder.mode(0o700);
                }
                builder.create(&current).map_err(|error| {
                    format!("criar diretório de ícone {}: {error}", current.display())
                })?;
                let meta = fs::symlink_metadata(&current).map_err(|error| {
                    format!(
                        "verificar diretório de ícone {}: {error}",
                        current.display()
                    )
                })?;
                if !meta.file_type().is_dir() || meta.file_type().is_symlink() {
                    return Err(format!(
                        "diretório de ícone inválido após criação: {}",
                        current.display()
                    ));
                }
            }
            Err(error) => {
                return Err(format!(
                    "verificar caminho de ícone {}: {error}",
                    current.display()
                ));
            }
        }
    }
    Ok(())
}

fn verify_regular_file(path: &Path, label: &str) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|error| format!("verificar {label} {}: {error}", path.display()))?;
    if !meta.file_type().is_file() || meta.file_type().is_symlink() {
        return Err(format!("{label} não é arquivo regular: {}", path.display()));
    }
    Ok(())
}

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Nome único (pid + nanos + contador) que evita colisão com iscas previsíveis.
fn temp_icon_path(base: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    base.join(format!(
        ".{ICON_FILE_NAME}.{}.{nanos}.{sequence}.tmp",
        std::process::id()
    ))
}

enum PublishError {
    NameTaken,
    Failed(String),
}

/// Publica o PNG usando `create_new(true)` (nunca segue nem trunca symlink no
/// temporário), `sync_all` e `rename` atômico; limpa o temporário em erro.
fn publish_icon_via_temp(path: &Path, tmp: &Path) -> Result<(), PublishError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(tmp) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return Err(PublishError::NameTaken);
        }
        Err(error) => {
            return Err(PublishError::Failed(format!(
                "criar arquivo de ícone {}: {error}",
                tmp.display()
            )));
        }
    };
    let result = (|| -> Result<(), String> {
        verify_regular_file(tmp, "arquivo temporário de ícone")?;
        file.write_all(EMBEDDED_ICON_PNG)
            .map_err(|error| format!("gravar ícone de notificação: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("sincronizar ícone de notificação: {error}"))?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(tmp, fs::Permissions::from_mode(0o644))
                .map_err(|error| format!("ajustar permissões do ícone: {error}"))?;
        }
        verify_regular_file(tmp, "arquivo temporário de ícone")?;
        fs::rename(tmp, path).map_err(|error| format!("publicar ícone de notificação: {error}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(PublishError::Failed)
}

fn write_icon_atomically(base: &Path, path: &Path) -> Result<(), String> {
    for _ in 0..8 {
        let tmp = temp_icon_path(base);
        match publish_icon_via_temp(path, &tmp) {
            Ok(()) => return Ok(()),
            Err(PublishError::NameTaken) => continue,
            Err(PublishError::Failed(error)) => return Err(error),
        }
    }
    Err("não foi possível criar arquivo temporário único para o ícone".into())
}

/// Grava o PNG embutido em `base/specrust.png` e devolve o caminho absoluto.
///
/// `base` é injetável para testes e deve ser absoluto. No Unix cria diretório
/// `0700` e PNG final `0644`, com escrita atômica via rename e nome temporário
/// único (`create_new`, `0600`), sem seguir symlink em `base`, no temporário
/// nem no destino final.
pub fn ensure_notification_icon(base: &Path) -> Result<PathBuf, String> {
    if !base.is_absolute() {
        return Err(format!(
            "diretório de ícone deve ser absoluto: {}",
            base.display()
        ));
    }
    ensure_base_directory(base)?;

    let path = base.join(ICON_FILE_NAME);
    let already_valid = fs::symlink_metadata(&path)
        .map(|meta| meta.file_type().is_file())
        .unwrap_or(false)
        && fs::read(&path).ok().as_deref() == Some(EMBEDDED_ICON_PNG);
    if already_valid {
        return Ok(path);
    }

    write_icon_atomically(base, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(name: &str) -> PathBuf {
        env::temp_dir().join(format!(
            "specrust-identity-{}-{}-{name}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn embedded_png_decodes_to_valid_rgba() {
        assert_eq!(
            &EMBEDDED_ICON_PNG[..8],
            b"\x89PNG\r\n\x1a\n",
            "cabeçalho PNG inválido"
        );
        let rgba = decode_app_icon_rgba(EMBEDDED_ICON_PNG).expect("PNG embutido válido");
        assert_eq!(rgba.width(), EXPECTED_ICON_SIZE);
        assert_eq!(rgba.height(), EXPECTED_ICON_SIZE);
        assert_eq!(
            rgba.len(),
            (EXPECTED_ICON_SIZE * EXPECTED_ICON_SIZE * 4) as usize
        );
        assert!(decode_app_icon_rgba(b"not a png").is_err());
    }

    #[test]
    fn notification_icon_helper_writes_absolute_png_with_safe_permissions() {
        let base = temp_base("icon");
        let path = ensure_notification_icon(&base).expect("gravar ícone");
        assert!(path.is_absolute());
        assert_eq!(path, base.join(ICON_FILE_NAME));
        assert!(path.exists());
        let bytes = fs::read(&path).expect("ler ícone gravado");
        assert!(!bytes.is_empty());
        assert_eq!(bytes.as_slice(), EMBEDDED_ICON_PNG);
        assert_eq!(
            decode_app_icon_rgba(&bytes).unwrap().width(),
            EXPECTED_ICON_SIZE
        );
        assert_eq!(ensure_notification_icon(&base).unwrap(), path);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&base).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o644
            );
        }
        let leftovers: Vec<_> = fs::read_dir(&base)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name.to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temporários deixados: {leftovers:?}");

        assert!(ensure_notification_icon(Path::new("relativo/specrust")).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_base_is_rejected_without_touching_target() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let root = temp_base("symlink-base");
        let target = root.join("alheio");
        fs::create_dir_all(&target).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o750)).unwrap();
        let sentinel = target.join(ICON_FILE_NAME);
        fs::write(&sentinel, b"conteudo preservado").unwrap();
        fs::set_permissions(&sentinel, fs::Permissions::from_mode(0o644)).unwrap();

        let base = root.join("specrust-link");
        symlink(&target, &base).unwrap();

        let error = ensure_notification_icon(&base).unwrap_err();
        assert!(error.contains("symlink"), "{error}");
        assert!(
            fs::symlink_metadata(&base)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o750
        );
        assert_eq!(fs::read(&sentinel).unwrap(), b"conteudo preservado");
        assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn preexisting_temp_symlink_is_not_followed_or_truncated() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let base = temp_base("symlink-temp");
        ensure_base_directory(&base).unwrap();
        let decoy_target = temp_base("decoy-target");
        fs::write(&decoy_target, b"isca intacta").unwrap();
        fs::set_permissions(&decoy_target, fs::Permissions::from_mode(0o644)).unwrap();

        let decoy = temp_icon_path(&base);
        symlink(&decoy_target, &decoy).unwrap();

        // Publicação direta no nome da isca falha sem tocar no alvo.
        let path = base.join(ICON_FILE_NAME);
        assert!(matches!(
            publish_icon_via_temp(&path, &decoy),
            Err(PublishError::NameTaken)
        ));
        assert_eq!(fs::read(&decoy_target).unwrap(), b"isca intacta");
        assert!(
            fs::symlink_metadata(&decoy)
                .unwrap()
                .file_type()
                .is_symlink()
        );

        // O fluxo normal gera outro nome único e grava o PNG corretamente.
        let written = ensure_notification_icon(&base).unwrap();
        assert_eq!(written, path);
        assert_eq!(fs::read(&written).unwrap(), EMBEDDED_ICON_PNG);
        assert_eq!(fs::read(&decoy_target).unwrap(), b"isca intacta");
        assert!(
            fs::symlink_metadata(&decoy)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_file(&decoy_target);
    }
}
