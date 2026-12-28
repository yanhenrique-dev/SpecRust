//! Pure OCR core for the Rust migration (F6): Tesseract language catalog,
//! validation/fallback rules, the asynchronous coordinator state machine,
//! inline-message descriptors and notification/text-extraction formatting.
//!
//! No Qt, threads or IO besides directory listing in [`language::discover_languages`];
//! the Qt shell injects Tesseract, timers, clipboard and notifications through
//! shims while every decision lives here.
#![forbid(unsafe_code)]

pub mod language;
pub mod menu;
pub mod messages;
pub mod selector;
pub mod state;
pub mod status;

pub use language::{
    InitialSelection, MAX_OCR_LANGUAGES, MIN_OCR_LANGUAGES, OSD_LANGUAGE, discover_languages,
    iso_code_for_tesseract, language_display_name, normalize_available_languages,
    select_initial_languages, validate_languages,
};
pub use menu::{
    LanguageMenu, LanguageMenuEntry, OCR_MENU_ICON, OCR_MENU_INITIALIZING_MESSAGE,
    OCR_MENU_NO_DATA_MESSAGE, OCR_MENU_TITLE, OCR_MENU_UNAVAILABLE_MESSAGE, build_language_menu,
};
pub use messages::{
    INLINE_BEHAVIOR_DELAY, INLINE_BEHAVIOR_TIMEOUT, INLINE_CONTROL_BUSY, INLINE_SUBTYPE_OCR,
    INLINE_TYPE_ERROR, INLINE_TYPE_INFORMATION, INLINE_TYPE_POSITIVE, InlineMessageSpec,
    OCR_NOTIFICATION_ACTION, OCR_NOTIFICATION_EVENT, OCR_NOTIFICATION_ICON, OCR_NOTIFICATION_TITLE,
    OcrNotification, inline_completed, inline_extracting, inline_failed, inline_for_recognition,
    inline_no_screenshot, inline_no_text, inline_not_available, languages_text, notification_for,
    notification_text, ocr_temp_filename,
};
pub use selector::{DEFAULT_OCR_LANGUAGE, LanguageItem, LanguageSelector};
pub use state::{
    CompletionOutcome, InitOutcome, OcrCoordinator, RecognitionRequest, RecognitionSignal,
    RejectReason, StartRecognition,
};
pub use status::{
    OCR_NOTIFICATION_RELEASE_DELAY_MS, OCR_NOTIFICATION_TIMEOUT_MS, OCR_TIMEOUT_MS, OcrStatus,
};
