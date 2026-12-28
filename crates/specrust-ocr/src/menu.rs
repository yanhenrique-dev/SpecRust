//! Export menu "Extract Text by Language" model, ported from
//! `ExportMenu::createOcrLanguageSubmenu` / `buildOcrLanguageSubmenu`.

use std::collections::BTreeMap;

use crate::status::OcrStatus;

/// Submenu title (`i18nc("@action:menu", "Extract Text by Language")`).
pub const OCR_MENU_TITLE: &str = "Extract Text by Language";
/// Theme icon used on the submenu action.
pub const OCR_MENU_ICON: &str = "document-scan";
/// Message shown when the engine failed to initialize.
pub const OCR_MENU_UNAVAILABLE_MESSAGE: &str =
    "OCR is not available. Please install Tesseract OCR.";
/// Message shown while the engine is still initializing.
pub const OCR_MENU_INITIALIZING_MESSAGE: &str = "OCR engine is initializing…";
/// Message shown when the engine is available but no language data was found.
pub const OCR_MENU_NO_DATA_MESSAGE: &str = "No OCR language data available.";

/// One action inside the OCR language submenu. `code` is `Some(tesseract
/// language code)` for actionable language entries and `None` for the
/// disabled informational message entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageMenuEntry {
    pub code: Option<String>,
    pub text: String,
    pub enabled: bool,
}

/// Enabled state + entries of the "Extract Text by Language" submenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageMenu {
    pub enabled: bool,
    pub entries: Vec<LanguageMenuEntry>,
}

/// Builds the submenu for the current OCR state.
///
/// - engine unavailable, status Error → disabled "OCR is not available. Please install Tesseract OCR."
/// - engine unavailable, any other status → disabled "OCR engine is initializing…"
/// - available but no language (or only `osd`) → disabled "No OCR language data available."
/// - available → one action per language (sorted by code, excluding `osd`),
///   all disabled while `Processing` (and the submenu itself disabled).
pub fn build_language_menu(
    available: bool,
    status: OcrStatus,
    languages: &BTreeMap<String, String>,
) -> LanguageMenu {
    if !available {
        let text = if status == OcrStatus::Error {
            OCR_MENU_UNAVAILABLE_MESSAGE
        } else {
            OCR_MENU_INITIALIZING_MESSAGE
        };
        return LanguageMenu {
            enabled: false,
            entries: vec![LanguageMenuEntry {
                code: None,
                text: text.to_string(),
                enabled: false,
            }],
        };
    }

    let entries: Vec<LanguageMenuEntry> = languages
        .iter()
        .filter(|(code, _)| code.as_str() != crate::language::OSD_LANGUAGE)
        .map(|(code, name)| LanguageMenuEntry {
            code: Some(code.clone()),
            text: if name.is_empty() {
                code.clone()
            } else {
                name.clone()
            },
            enabled: true,
        })
        .collect();

    if entries.is_empty() {
        return LanguageMenu {
            enabled: false,
            entries: vec![LanguageMenuEntry {
                code: None,
                text: OCR_MENU_NO_DATA_MESSAGE.to_string(),
                enabled: false,
            }],
        };
    }

    let busy = status == OcrStatus::Processing;
    let entries = entries
        .into_iter()
        .map(|entry| LanguageMenuEntry {
            enabled: !busy,
            ..entry
        })
        .collect();
    LanguageMenu {
        enabled: !busy,
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn languages() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("afr".to_string(), "Afrikaans".to_string()),
            ("eng".to_string(), "English".to_string()),
            ("spa".to_string(), "Español".to_string()),
            (
                "osd".to_string(),
                "Orientation and Script Detection".to_string(),
            ),
        ])
    }

    #[test]
    fn menu_constants_match_upstream_texts() {
        assert_eq!(OCR_MENU_TITLE, "Extract Text by Language");
        assert_eq!(OCR_MENU_ICON, "document-scan");
        assert_eq!(
            OCR_MENU_UNAVAILABLE_MESSAGE,
            "OCR is not available. Please install Tesseract OCR."
        );
        assert_eq!(OCR_MENU_INITIALIZING_MESSAGE, "OCR engine is initializing…");
        assert_eq!(OCR_MENU_NO_DATA_MESSAGE, "No OCR language data available.");
    }

    #[test]
    fn unavailable_error_shows_install_message_and_disables_menu() {
        let menu = build_language_menu(false, OcrStatus::Error, &languages());
        assert!(!menu.enabled);
        assert_eq!(menu.entries.len(), 1);
        let entry = &menu.entries[0];
        assert_eq!(entry.code, None);
        assert!(!entry.enabled);
        assert_eq!(
            entry.text,
            "OCR is not available. Please install Tesseract OCR."
        );
    }

    #[test]
    fn unavailable_non_error_shows_initializing_message() {
        for status in [OcrStatus::Ready, OcrStatus::Processing] {
            let menu = build_language_menu(false, status, &languages());
            assert!(!menu.enabled);
            assert_eq!(menu.entries.len(), 1);
            assert_eq!(menu.entries[0].text, "OCR engine is initializing…");
            assert!(!menu.entries[0].enabled);
            assert_eq!(menu.entries[0].code, None);
        }
    }

    #[test]
    fn available_without_languages_shows_no_data_message() {
        let menu = build_language_menu(true, OcrStatus::Ready, &BTreeMap::new());
        assert!(!menu.enabled);
        assert_eq!(menu.entries.len(), 1);
        assert_eq!(menu.entries[0].text, "No OCR language data available.");
        assert!(!menu.entries[0].enabled);
        assert_eq!(menu.entries[0].code, None);

        let only_osd = BTreeMap::from([(
            "osd".to_string(),
            "Orientation and Script Detection".to_string(),
        )]);
        let menu = build_language_menu(true, OcrStatus::Ready, &only_osd);
        assert!(!menu.enabled);
        assert_eq!(menu.entries.len(), 1);
        assert_eq!(menu.entries[0].text, "No OCR language data available.");
    }

    #[test]
    fn available_ready_lists_sorted_languages_excluding_osd() {
        let menu = build_language_menu(true, OcrStatus::Ready, &languages());
        assert!(menu.enabled);
        assert_eq!(menu.entries.len(), 3);
        let codes: Vec<Option<&str>> = menu
            .entries
            .iter()
            .map(|entry| entry.code.as_deref())
            .collect();
        assert_eq!(codes, vec![Some("afr"), Some("eng"), Some("spa")]);
        let texts: Vec<&str> = menu
            .entries
            .iter()
            .map(|entry| entry.text.as_str())
            .collect();
        assert_eq!(texts, vec!["Afrikaans", "English", "Español"]);
        assert!(menu.entries.iter().all(|entry| entry.enabled));
    }

    #[test]
    fn processing_disables_menu_and_every_language_action() {
        let menu = build_language_menu(true, OcrStatus::Processing, &languages());
        assert!(!menu.enabled);
        assert_eq!(menu.entries.len(), 3);
        assert!(menu.entries.iter().all(|entry| !entry.enabled));
        assert!(menu.entries.iter().all(|entry| entry.code.is_some()));
    }

    #[test]
    fn error_status_with_available_engine_keeps_languages_enabled() {
        // Upstream only checks isAvailable()/Processing after availability;
        // an Error status while available (e.g. failed last recognition)
        // still lists languages (not busy).
        let menu = build_language_menu(true, OcrStatus::Error, &languages());
        assert!(menu.enabled);
        assert_eq!(menu.entries.len(), 3);
        assert!(menu.entries.iter().all(|entry| entry.enabled));
    }

    #[test]
    fn entry_without_display_name_falls_back_to_code() {
        let map = BTreeMap::from([("afr".to_string(), String::new())]);
        let menu = build_language_menu(true, OcrStatus::Ready, &map);
        assert_eq!(menu.entries[0].text, "afr");
        assert_eq!(menu.entries[0].code.as_deref(), Some("afr"));
    }
}
