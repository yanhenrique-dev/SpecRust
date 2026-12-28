//! Área de transferência em Rust puro via `arboard` (X11 e Wayland
//! data-control), sem `wl-copy`/`xclip` externos.

pub fn copy_text(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|error| error.to_string())?;
    clipboard
        .set_text(text.to_owned())
        .map_err(|error| error.to_string())
}

/// Copia a imagem RGBA (8 bits por canal) como PNG para a área de transferência.
pub fn copy_image(rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return Err("dimensões inválidas da imagem".to_string());
    }
    let mut clipboard = arboard::Clipboard::new().map_err(|error| error.to_string())?;
    let image = arboard::ImageData {
        width: width as usize,
        height: height as usize,
        bytes: std::borrow::Cow::Borrowed(rgba),
    };
    clipboard
        .set_image(image)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_text_reports_error_without_display_or_fails_cleanly() {
        // Sem sessão gráfica o arboard retorna erro; com sessão copia e lê de volta.
        match copy_text("SpecRust clipboard test") {
            Ok(()) => {
                let mut clipboard = arboard::Clipboard::new().unwrap();
                assert_eq!(clipboard.get_text().unwrap(), "SpecRust clipboard test");
            }
            Err(error) => assert!(!error.is_empty()),
        }
    }

    #[test]
    fn copy_image_rejects_invalid_dimensions() {
        assert!(copy_image(&[], 0, 10).is_err());
        assert!(copy_image(&[0; 4], 2, 2).is_err());
    }
}
