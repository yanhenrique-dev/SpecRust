//! Inline-message descriptors, notification composition and temp-file naming
//! for OCR, ported from `SpectacleCore.cpp` (`onOcrTextRecognized`,
//! `performOcrExtraction`) and `OcrManager.cpp`.

use std::collections::BTreeMap;

use crate::state::RecognitionSignal;

// InlineMessageModel enums (must match `inline_message_model.rs`).
pub const INLINE_TYPE_INFORMATION: i32 = 0;
pub const INLINE_TYPE_POSITIVE: i32 = 1;
pub const INLINE_TYPE_ERROR: i32 = 2;
pub const INLINE_SUBTYPE_OCR: i32 = 5;
pub const INLINE_CONTROL_BUSY: i32 = 4;
pub const INLINE_BEHAVIOR_TIMEOUT: i32 = 1;
pub const INLINE_BEHAVIOR_DELAY: i32 = 2;

/// Notification identifiers from `spectacle.notifyrc`.
pub const OCR_NOTIFICATION_EVENT: &str = "ocrTextExtracted";
pub const OCR_NOTIFICATION_TITLE: &str = "Text Extracted";
pub const OCR_NOTIFICATION_ICON: &str = "document-scan";
pub const OCR_NOTIFICATION_ACTION: &str = "Open in Text Editor";

/// Push performed by an inline message; field values match `InlineMessageModel::push`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InlineMessageSpec {
    pub text: &'static str,
    pub item_type: i32,
    pub subtype: i32,
    pub controls: i32,
    pub behaviors: i32,
}

/// `performOcrExtraction`: "Extracting text from image..." (Information, OCR, Busy, Delay).
pub fn inline_extracting() -> InlineMessageSpec {
    InlineMessageSpec {
        text: "Extracting text from image...",
        item_type: INLINE_TYPE_INFORMATION,
        subtype: INLINE_SUBTYPE_OCR,
        controls: INLINE_CONTROL_BUSY,
        behaviors: INLINE_BEHAVIOR_DELAY,
    }
}

/// `onOcrTextRecognized`: "Text extraction completed" (Positive, OCR, Timeout).
pub fn inline_completed() -> InlineMessageSpec {
    InlineMessageSpec {
        text: "Text extraction completed",
        item_type: INLINE_TYPE_POSITIVE,
        subtype: INLINE_SUBTYPE_OCR,
        controls: 0,
        behaviors: INLINE_BEHAVIOR_TIMEOUT,
    }
}

/// `onOcrTextRecognized`: "No text found in the image" (Information, OCR).
pub fn inline_no_text() -> InlineMessageSpec {
    InlineMessageSpec {
        text: "No text found in the image",
        item_type: INLINE_TYPE_INFORMATION,
        subtype: INLINE_SUBTYPE_OCR,
        controls: 0,
        behaviors: 0,
    }
}

/// `onOcrTextRecognized`: "Text extraction failed" (Error, OCR).
pub fn inline_failed() -> InlineMessageSpec {
    InlineMessageSpec {
        text: "Text extraction failed",
        item_type: INLINE_TYPE_ERROR,
        subtype: INLINE_SUBTYPE_OCR,
        controls: 0,
        behaviors: 0,
    }
}

/// `performOcrExtraction`: "OCR is not available." (Error, OCR).
pub fn inline_not_available() -> InlineMessageSpec {
    InlineMessageSpec {
        text: "OCR is not available.",
        item_type: INLINE_TYPE_ERROR,
        subtype: INLINE_SUBTYPE_OCR,
        controls: 0,
        behaviors: 0,
    }
}

/// `performOcrExtraction`: "No screenshot available." (Error, OCR).
pub fn inline_no_screenshot() -> InlineMessageSpec {
    InlineMessageSpec {
        text: "No screenshot available.",
        item_type: INLINE_TYPE_ERROR,
        subtype: INLINE_SUBTYPE_OCR,
        controls: 0,
        behaviors: 0,
    }
}

/// Maps a `textRecognized` signal to the inline message pushed by
/// `SpectacleCore::onOcrTextRecognized`.
pub fn inline_for_recognition(signal: &RecognitionSignal) -> InlineMessageSpec {
    if !signal.success {
        inline_failed()
    } else if signal.text.is_empty() {
        inline_no_text()
    } else {
        inline_completed()
    }
}

/// Port of the language list formatting in `onOcrTextRecognized`:
/// one language -> name; two -> "A and B"; three or more -> "A, B, C".
pub fn languages_text(codes: &[String], names: &BTreeMap<String, String>) -> String {
    let mut display: Vec<String> = Vec::new();
    for code in codes {
        let name = names.get(code).cloned().unwrap_or_else(|| code.clone());
        if !display.contains(&name) {
            display.push(name);
        }
    }
    match display.as_slice() {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        many => many.join(", "),
    }
}

/// Port of `xi18nc("@info:notification", "Text copied to clipboard.<nl/>Languages used: %1", ...)`.
pub fn notification_text(languages_text: &str) -> String {
    format!("Text copied to clipboard.\nLanguages used: {languages_text}")
}

/// Notification payload emitted for a successful, non-empty OCR result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrNotification {
    pub event: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub action_label: &'static str,
    pub text: String,
}

/// Builds the `ocrTextExtracted` notification for a recognition signal.
/// Returns `None` for failures and empty text (matching upstream: the
/// notification block runs only after those early returns).
pub fn notification_for(
    signal: &RecognitionSignal,
    names: &BTreeMap<String, String>,
) -> Option<OcrNotification> {
    if !signal.success || signal.text.is_empty() {
        return None;
    }
    let languages = languages_text(&signal.languages, names);
    Some(OcrNotification {
        event: OCR_NOTIFICATION_EVENT,
        title: OCR_NOTIFICATION_TITLE,
        icon: OCR_NOTIFICATION_ICON,
        action_label: OCR_NOTIFICATION_ACTION,
        text: notification_text(&languages),
    })
}

/// Temporary filename for "Open in Text Editor": `spectacle_ocr_%1.txt` with
/// `%1` formatted as `yyyyMMdd_HHmmss` by the caller.
pub fn ocr_temp_filename(timestamp: &str) -> String {
    format!("spectacle_ocr_{timestamp}.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn names() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("eng".to_string(), "English".to_string()),
            ("spa".to_string(), "Español".to_string()),
            ("afr".to_string(), "Afrikaans".to_string()),
        ])
    }

    #[test]
    fn inline_message_specs_match_upstream_texts_and_flags() {
        assert_eq!(
            inline_extracting(),
            InlineMessageSpec {
                text: "Extracting text from image...",
                item_type: 0,
                subtype: 5,
                controls: 4,
                behaviors: 2,
            }
        );
        assert_eq!(
            inline_completed(),
            InlineMessageSpec {
                text: "Text extraction completed",
                item_type: 1,
                subtype: 5,
                controls: 0,
                behaviors: 1,
            }
        );
        assert_eq!(inline_no_text().text, "No text found in the image");
        assert_eq!(inline_no_text().item_type, 0);
        assert_eq!(inline_failed().text, "Text extraction failed");
        assert_eq!(inline_failed().item_type, 2);
        assert_eq!(inline_not_available().text, "OCR is not available.");
        assert_eq!(inline_no_screenshot().text, "No screenshot available.");
    }

    #[test]
    fn recognition_signal_maps_to_inline_message() {
        let failed = RecognitionSignal {
            text: String::new(),
            languages: vec![],
            success: false,
        };
        assert_eq!(inline_for_recognition(&failed), inline_failed());

        let empty = RecognitionSignal {
            text: String::new(),
            languages: strings(&["eng"]),
            success: true,
        };
        assert_eq!(inline_for_recognition(&empty), inline_no_text());

        let done = RecognitionSignal {
            text: "hello".to_string(),
            languages: strings(&["eng"]),
            success: true,
        };
        assert_eq!(inline_for_recognition(&done), inline_completed());
    }

    #[test]
    fn languages_text_formats_one_two_and_many() {
        let names = names();
        assert_eq!(languages_text(&strings(&["eng"]), &names), "English");
        assert_eq!(
            languages_text(&strings(&["eng", "spa"]), &names),
            "English and Español"
        );
        assert_eq!(
            languages_text(&strings(&["eng", "spa", "afr"]), &names),
            "English, Español, Afrikaans"
        );
    }

    #[test]
    fn languages_text_dedupes_display_names_and_falls_back_to_code() {
        let names = BTreeMap::from([
            ("eng".to_string(), "English".to_string()),
            ("en".to_string(), "English".to_string()),
        ]);
        assert_eq!(
            languages_text(&strings(&["eng", "en", "xyz"]), &names),
            "English and xyz"
        );
        assert_eq!(languages_text(&[], &names), "");
    }

    #[test]
    fn notification_text_contains_newline_and_languages() {
        assert_eq!(
            notification_text("English and Español"),
            "Text copied to clipboard.\nLanguages used: English and Español"
        );
    }

    #[test]
    fn notification_built_only_for_non_empty_success() {
        let names = names();
        let success = RecognitionSignal {
            text: "hello".to_string(),
            languages: strings(&["eng", "spa"]),
            success: true,
        };
        let notification = notification_for(&success, &names).unwrap();
        assert_eq!(notification.event, "ocrTextExtracted");
        assert_eq!(notification.title, "Text Extracted");
        assert_eq!(notification.icon, "document-scan");
        assert_eq!(notification.action_label, "Open in Text Editor");
        assert_eq!(
            notification.text,
            "Text copied to clipboard.\nLanguages used: English and Español"
        );

        let empty = RecognitionSignal {
            text: String::new(),
            languages: strings(&["eng"]),
            success: true,
        };
        assert!(notification_for(&empty, &names).is_none());
        let failed = RecognitionSignal {
            text: String::new(),
            languages: vec![],
            success: false,
        };
        assert!(notification_for(&failed, &names).is_none());
    }

    #[test]
    fn temp_filename_matches_upstream_pattern() {
        assert_eq!(
            ocr_temp_filename("20261226_153045"),
            "spectacle_ocr_20261226_153045.txt"
        );
    }
}
