//! Identidade desktop compartilhada: `app_id`, nome e ícone PNG embutido.
//!
//! O `app_id` precisa coincidir com `StartupWMClass`/`X-DBUS-ServiceName` do
//! `.desktop`, com `Hint::DesktopEntry` das notificações e com o overlay de
//! região para que o KDE Plasma associe janela, notificações, taskbar e
//! lançador ao mesmo aplicativo.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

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

/// Grava o PNG embutido em `base/specrust.png` e devolve o caminho absoluto.
///
/// `base` é injetável para testes e deve ser absoluto. No Unix cria diretório
/// `0700` e arquivo `0600`, com escrita atômica via rename para não expor um
/// arquivo parcial nem seguir symlink pré-existente.
pub fn ensure_notification_icon(base: &Path) -> Result<PathBuf, String> {
    if !base.is_absolute() {
        return Err(format!(
            "diretório de ícone deve ser absoluto: {}",
            base.display()
        ));
    }
    fs::create_dir_all(base)
        .map_err(|error| format!("criar diretório de ícone {}: {error}", base.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(base, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("ajustar permissões de {}: {error}", base.display()))?;
    }

    let path = base.join(ICON_FILE_NAME);
    let already_valid = fs::symlink_metadata(&path)
        .map(|meta| meta.file_type().is_file())
        .unwrap_or(false)
        && fs::read(&path).ok().as_deref() == Some(EMBEDDED_ICON_PNG);
    if already_valid {
        return Ok(path);
    }

    let tmp = base.join(format!(".{ICON_FILE_NAME}.{}.tmp", std::process::id()));
    let result = (|| -> Result<(), String> {
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&tmp)
            .map_err(|error| format!("criar arquivo de ícone: {error}"))?;
        file.write_all(EMBEDDED_ICON_PNG)
            .map_err(|error| format!("gravar ícone de notificação: {error}"))?;
        file.flush()
            .map_err(|error| format!("sincronizar ícone de notificação: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("ajustar permissões do ícone: {error}"))?;
        }
        fs::rename(&tmp, &path)
            .map_err(|error| format!("publicar ícone de notificação: {error}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map(|()| path)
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
                0o600
            );
        }

        assert!(ensure_notification_icon(Path::new("relativo/specrust")).is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
