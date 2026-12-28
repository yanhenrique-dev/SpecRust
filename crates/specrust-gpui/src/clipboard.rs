//! Área de transferência em Rust puro via `arboard` (X11 e Wayland
//! data-control), sem `wl-copy`/`xclip` externos.

pub fn copy_text(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|error| error.to_string())?;
    clipboard
        .set_text(text.to_owned())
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
}
