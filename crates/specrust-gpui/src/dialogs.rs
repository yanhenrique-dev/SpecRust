//! Diálogos nativos do desktop via xdg-desktop-portal
//! (`org.freedesktop.portal.FileChooser`), sem QFileDialog/Qt.
use std::path::PathBuf;

use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};

/// Abre o diálogo "Salvar como" do portal e devolve o caminho escolhido.
/// Retorna `Ok(None)` quando o usuário cancela.
pub fn save_file_dialog(
    title: &str,
    current_name: Option<&str>,
) -> Result<Option<PathBuf>, String> {
    let mut request = SelectedFiles::save_file()
        .title(title)
        .accept_label("Salvar")
        .modal(true)
        .filter(
            FileFilter::new("Imagens")
                .mimetype("image/png")
                .mimetype("image/jpeg")
                .mimetype("image/webp"),
        )
        .filter(FileFilter::new("Todos os arquivos").glob("*"));
    if let Some(name) = current_name {
        request = request.current_name(name);
    }
    let request = pollster::block_on(request.send()).map_err(|error| error.to_string())?;
    let selected = request.response().map_err(|error| error.to_string())?;
    let Some(uri) = selected.uris().first() else {
        return Ok(None);
    };
    Ok(Some(file_uri_to_path(uri.as_str())))
}

/// Converte `file:///caminho%20com%20espacos.png` em `PathBuf`.
pub fn file_uri_to_path(uri: &str) -> PathBuf {
    let raw = uri.strip_prefix("file://").unwrap_or(uri);
    let raw = raw.strip_prefix("localhost").unwrap_or(raw);
    PathBuf::from(percent_decode(raw))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (
                (bytes[index + 1] as char).to_digit(16),
                (bytes[index + 2] as char).to_digit(16),
            )
        {
            out.push(((high << 4) | low) as u8);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_file_uris_with_spaces_and_utf8() {
        assert_eq!(
            file_uri_to_path("file:///tmp/Minha%20Captura.png"),
            PathBuf::from("/tmp/Minha Captura.png")
        );
        assert_eq!(
            file_uri_to_path("file://localhost/home/u/Imagem%20%C3%A9.png"),
            PathBuf::from("/home/u/Imagem é.png")
        );
        assert_eq!(
            file_uri_to_path("/tmp/simples.png"),
            PathBuf::from("/tmp/simples.png")
        );
    }
}
