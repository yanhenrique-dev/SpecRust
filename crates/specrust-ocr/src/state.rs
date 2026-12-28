//! Pure state machine for the asynchronous OCR manager (`OcrManager`).
//!
//! The Qt shell owns the Tesseract worker thread, the 30 s timeout timer and
//! the clipboard/notifications; it forwards worker callbacks here and applies
//! the returned decisions.

use crate::language::{normalize_available_languages, select_initial_languages};
use crate::status::OcrStatus;

/// Why a recognition request was rejected before reaching the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectReason {
    /// Engine not initialized / initialization failed.
    NotAvailable,
    /// Another recognition is already running.
    AlreadyProcessing,
    /// Null/empty image.
    InvalidImage,
}

/// Languages handed to the worker when a request is accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartRecognition {
    pub languages: Vec<String>,
    /// True when a temporary language code was used for this request only.
    pub one_off: bool,
}

/// Result of [`OcrCoordinator::request_recognition`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecognitionRequest {
    Accepted(StartRecognition),
    Rejected(RejectReason),
}

/// Result of [`OcrCoordinator::initialize`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitOutcome {
    pub success: bool,
    pub available_languages: Vec<String>,
    pub active_languages: Vec<String>,
    /// When set, the shell must persist these languages (settings fallback).
    pub persist_languages: Option<Vec<String>>,
}

/// Payload of `OcrManager::textRecognized`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognitionSignal {
    pub text: String,
    pub languages: Vec<String>,
    pub success: bool,
}

/// Result of [`OcrCoordinator::complete_recognition`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionOutcome {
    pub signal: RecognitionSignal,
    /// New status after handling the worker result.
    pub status: OcrStatus,
    /// True when non-empty text must be copied to the clipboard.
    pub copy_text: bool,
    /// When set, the worker should be asked to restore these languages.
    pub restore_languages: Option<Vec<String>>,
}

/// Pure coordinator mirroring `OcrManager`'s language bookkeeping and status
/// transitions.
#[derive(Clone, Debug)]
pub struct OcrCoordinator {
    status: OcrStatus,
    available: bool,
    available_languages: Vec<String>,
    configured_languages: Vec<String>,
    active_languages: Vec<String>,
    pending_configured_languages: Vec<String>,
    config_sync_suspended: bool,
    should_restore_to_configured: bool,
}

impl Default for OcrCoordinator {
    fn default() -> Self {
        Self {
            status: OcrStatus::Ready,
            available: false,
            available_languages: Vec::new(),
            configured_languages: Vec::new(),
            active_languages: Vec::new(),
            pending_configured_languages: Vec::new(),
            config_sync_suspended: false,
            should_restore_to_configured: false,
        }
    }
}

impl OcrCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self) -> OcrStatus {
        self.status
    }

    pub fn is_available(&self) -> bool {
        self.available
    }

    pub fn available_languages(&self) -> &[String] {
        &self.available_languages
    }

    pub fn configured_languages(&self) -> &[String] {
        &self.configured_languages
    }

    pub fn active_languages(&self) -> &[String] {
        &self.active_languages
    }

    pub fn pending_configured_languages(&self) -> &[String] {
        &self.pending_configured_languages
    }

    pub fn is_config_sync_suspended(&self) -> bool {
        self.config_sync_suspended
    }

    /// `OcrManager::currentLanguageCode`: active languages joined with `+`.
    pub fn current_language_code(&self) -> String {
        self.active_languages.join("+")
    }

    /// Port of `OcrManager::handleInitializationComplete` + worker init
    /// selection. `available_from_engine` is the discovered language list.
    pub fn initialize(
        &mut self,
        configured_from_settings: &[String],
        available_from_engine: &[String],
        success: bool,
    ) -> InitOutcome {
        if !success {
            self.available = false;
            self.status = OcrStatus::Error;
            self.available_languages.clear();
            self.configured_languages.clear();
            self.active_languages.clear();
            self.pending_configured_languages.clear();
            self.should_restore_to_configured = false;
            return InitOutcome {
                success: false,
                available_languages: Vec::new(),
                active_languages: Vec::new(),
                persist_languages: None,
            };
        }

        let available = normalize_available_languages(available_from_engine);
        let Some(selection) = select_initial_languages(configured_from_settings, &available) else {
            self.available = false;
            self.status = OcrStatus::Error;
            self.available_languages = available;
            self.configured_languages.clear();
            self.active_languages.clear();
            return InitOutcome {
                success: false,
                available_languages: self.available_languages.clone(),
                active_languages: Vec::new(),
                persist_languages: None,
            };
        };

        self.available = true;
        self.status = OcrStatus::Ready;
        self.available_languages = available;
        self.active_languages = selection.active.clone();
        self.configured_languages = selection.active.clone();
        self.pending_configured_languages.clear();
        self.should_restore_to_configured = false;

        let persist_languages = if configured_from_settings != self.configured_languages.as_slice()
        {
            Some(self.configured_languages.clone())
        } else {
            None
        };

        InitOutcome {
            success: true,
            available_languages: self.available_languages.clone(),
            active_languages: self.active_languages.clone(),
            persist_languages,
        }
    }

    /// Port of `OcrManager::handleLanguagesChanged`.
    ///
    /// Returns the active languages to persist when a pending configured
    /// change succeeded.
    pub fn languages_changed(
        &mut self,
        active_from_worker: &[String],
        success: bool,
    ) -> Option<Vec<String>> {
        if !success {
            self.pending_configured_languages.clear();
            return None;
        }

        self.active_languages = active_from_worker.to_vec();

        if !self.pending_configured_languages.is_empty() {
            self.configured_languages = active_from_worker.to_vec();
            self.pending_configured_languages.clear();
            return Some(self.configured_languages.clone());
        }
        None
    }

    /// Port of `OcrManager::setLanguagesByCode`. Returns the language list to
    /// send to the worker, or `None` when ignored (empty / unavailable).
    pub fn set_languages_by_code(&mut self, language_codes: &[String]) -> Option<Vec<String>> {
        if language_codes.is_empty() || !self.available {
            return None;
        }
        self.pending_configured_languages = language_codes.to_vec();
        Some(language_codes.to_vec())
    }

    /// Port of `OcrManager::setConfigSyncSuspended`. Returns the language list
    /// to apply on resume when settings changed while suspended.
    pub fn set_config_sync_suspended(
        &mut self,
        suspended: bool,
        settings_languages: &[String],
    ) -> Option<Vec<String>> {
        if self.config_sync_suspended == suspended {
            return None;
        }
        self.config_sync_suspended = suspended;
        if !suspended
            && !settings_languages.is_empty()
            && settings_languages != self.configured_languages.as_slice()
        {
            self.pending_configured_languages = settings_languages.to_vec();
            return Some(settings_languages.to_vec());
        }
        None
    }

    /// Port of `OcrManager::recognizeText` / `recognizeTextWithLanguage`
    /// validation and `beginRecognition` status transition.
    ///
    /// An empty or `None` `language_code` uses the configured languages; a
    /// non-empty code runs a one-off recognition and restores the configured
    /// languages at completion when active != configured.
    pub fn request_recognition(
        &mut self,
        image_valid: bool,
        language_code: Option<&str>,
    ) -> RecognitionRequest {
        if !self.available {
            return RecognitionRequest::Rejected(RejectReason::NotAvailable);
        }
        if self.status == OcrStatus::Processing {
            return RecognitionRequest::Rejected(RejectReason::AlreadyProcessing);
        }
        if !image_valid {
            return RecognitionRequest::Rejected(RejectReason::InvalidImage);
        }

        let one_off = language_code.filter(|code| !code.is_empty());
        let (languages, one_off) = match one_off {
            Some(code) => {
                // A temporary language only needs restoring when it differs
                // from the configured list; the parity matrix requires the
                // configured languages to be active again at the end.
                let differs_from_configured =
                    !(self.configured_languages.len() == 1 && self.configured_languages[0] == code);
                self.should_restore_to_configured =
                    differs_from_configured && !self.configured_languages.is_empty();
                (vec![code.to_string()], true)
            }
            None => {
                self.should_restore_to_configured = false;
                (self.configured_languages.clone(), false)
            }
        };

        self.status = OcrStatus::Processing;
        RecognitionRequest::Accepted(StartRecognition { languages, one_off })
    }

    /// Port of `OcrManager::handleRecognitionComplete`.
    pub fn complete_recognition(
        &mut self,
        text: &str,
        active_from_worker: &[String],
        success: bool,
    ) -> CompletionOutcome {
        self.active_languages = active_from_worker.to_vec();

        let restore_languages =
            if self.should_restore_to_configured && !self.configured_languages.is_empty() {
                self.should_restore_to_configured = false;
                Some(self.configured_languages.clone())
            } else {
                self.should_restore_to_configured = false;
                None
            };

        if success {
            self.status = OcrStatus::Ready;
            let copy_text = !text.is_empty();
            CompletionOutcome {
                signal: RecognitionSignal {
                    text: text.to_string(),
                    languages: self.active_languages.clone(),
                    success: true,
                },
                status: self.status,
                copy_text,
                restore_languages,
            }
        } else {
            self.status = OcrStatus::Error;
            CompletionOutcome {
                signal: RecognitionSignal {
                    text: String::new(),
                    languages: Vec::new(),
                    success: false,
                },
                status: self.status,
                copy_text: false,
                restore_languages,
            }
        }
    }

    /// Port of the 30 s `m_timeoutTimer` handler: marks Error and emits
    /// `textRecognized("", [], false)`. The worker may still complete later.
    pub fn timeout(&mut self) -> RecognitionSignal {
        self.status = OcrStatus::Error;
        RecognitionSignal {
            text: String::new(),
            languages: Vec::new(),
            success: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::MAX_OCR_LANGUAGES;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn ready_coordinator(configured: &[&str]) -> OcrCoordinator {
        let mut coordinator = OcrCoordinator::new();
        let outcome =
            coordinator.initialize(&strings(configured), &strings(&["afr", "eng", "spa"]), true);
        assert!(outcome.success);
        coordinator
    }

    #[test]
    fn initial_state_matches_cpp_defaults() {
        let coordinator = OcrCoordinator::new();
        assert_eq!(coordinator.status(), OcrStatus::Ready);
        assert!(!coordinator.is_available());
        assert!(coordinator.available_languages().is_empty());
        assert!(coordinator.configured_languages().is_empty());
        assert!(coordinator.active_languages().is_empty());
        assert_eq!(coordinator.current_language_code(), "");
    }

    #[test]
    fn init_failure_marks_error_and_unavailable() {
        let mut coordinator = OcrCoordinator::new();
        let outcome = coordinator.initialize(&strings(&["eng"]), &[], false);
        assert!(!outcome.success);
        assert!(outcome.persist_languages.is_none());
        assert!(!coordinator.is_available());
        assert_eq!(coordinator.status(), OcrStatus::Error);
    }

    #[test]
    fn init_without_available_languages_fails() {
        let mut coordinator = OcrCoordinator::new();
        let outcome = coordinator.initialize(&strings(&["eng"]), &strings(&["osd"]), true);
        assert!(!outcome.success);
        assert_eq!(coordinator.status(), OcrStatus::Error);
        assert!(!coordinator.is_available());
    }

    #[test]
    fn init_accepts_configured_languages() {
        let mut coordinator = OcrCoordinator::new();
        let outcome = coordinator.initialize(
            &strings(&["eng", "spa"]),
            &strings(&["eng", "afr", "spa"]),
            true,
        );
        assert!(outcome.success);
        assert_eq!(outcome.available_languages, strings(&["afr", "eng", "spa"]));
        assert_eq!(outcome.active_languages, strings(&["eng", "spa"]));
        assert!(outcome.persist_languages.is_none());
        assert_eq!(coordinator.status(), OcrStatus::Ready);
        assert_eq!(coordinator.current_language_code(), "eng+spa");
    }

    #[test]
    fn init_falls_back_and_requests_persist_when_configured_invalid() {
        let mut coordinator = OcrCoordinator::new();
        let outcome = coordinator.initialize(&strings(&["xxx"]), &strings(&["afr", "eng"]), true);
        assert!(outcome.success);
        assert_eq!(outcome.active_languages, strings(&["afr"]));
        assert_eq!(outcome.persist_languages, Some(strings(&["afr"])));
        assert_eq!(coordinator.configured_languages(), strings(&["afr"]));
    }

    #[test]
    fn init_clamps_configured_languages_to_four() {
        let mut coordinator = OcrCoordinator::new();
        let outcome = coordinator.initialize(
            &strings(&["afr", "eng", "spa", "deu", "fra"]),
            &strings(&["afr", "deu", "eng", "fra", "spa"]),
            true,
        );
        assert_eq!(outcome.active_languages.len(), MAX_OCR_LANGUAGES);
        assert_eq!(
            outcome.active_languages,
            strings(&["afr", "eng", "spa", "deu"])
        );
        assert_eq!(
            outcome.persist_languages,
            Some(strings(&["afr", "eng", "spa", "deu"]))
        );
    }

    #[test]
    fn request_rejects_when_unavailable_or_processing_or_invalid() {
        let mut coordinator = OcrCoordinator::new();
        assert_eq!(
            coordinator.request_recognition(true, None),
            RecognitionRequest::Rejected(RejectReason::NotAvailable)
        );

        let mut coordinator = ready_coordinator(&["eng"]);
        assert_eq!(
            coordinator.request_recognition(false, None),
            RecognitionRequest::Rejected(RejectReason::InvalidImage)
        );
        let accepted = coordinator.request_recognition(true, None);
        assert!(matches!(accepted, RecognitionRequest::Accepted(_)));
        assert_eq!(coordinator.status(), OcrStatus::Processing);
        assert_eq!(
            coordinator.request_recognition(true, None),
            RecognitionRequest::Rejected(RejectReason::AlreadyProcessing)
        );
        // Processing check precedes the invalid-image check like upstream.
        assert_eq!(
            coordinator.request_recognition(false, None),
            RecognitionRequest::Rejected(RejectReason::AlreadyProcessing)
        );
    }

    #[test]
    fn request_uses_configured_languages_by_default() {
        let mut coordinator = ready_coordinator(&["eng", "spa"]);
        let request = coordinator.request_recognition(true, None);
        assert_eq!(
            request,
            RecognitionRequest::Accepted(StartRecognition {
                languages: strings(&["eng", "spa"]),
                one_off: false,
            })
        );
        assert_eq!(coordinator.status(), OcrStatus::Processing);
    }

    #[test]
    fn request_empty_language_code_behaves_like_configured() {
        let mut coordinator = ready_coordinator(&["eng"]);
        let request = coordinator.request_recognition(true, Some(""));
        assert_eq!(
            request,
            RecognitionRequest::Accepted(StartRecognition {
                languages: strings(&["eng"]),
                one_off: false,
            })
        );
    }

    #[test]
    fn one_off_language_restores_configured_after_success() {
        let mut coordinator = ready_coordinator(&["eng", "spa"]);
        let request = coordinator.request_recognition(true, Some("afr"));
        assert_eq!(
            request,
            RecognitionRequest::Accepted(StartRecognition {
                languages: strings(&["afr"]),
                one_off: true,
            })
        );
        let outcome = coordinator.complete_recognition("hello", &strings(&["afr"]), true);
        assert!(outcome.signal.success);
        assert_eq!(outcome.signal.text, "hello");
        assert_eq!(outcome.signal.languages, strings(&["afr"]));
        assert_eq!(outcome.status, OcrStatus::Ready);
        assert!(outcome.copy_text);
        assert_eq!(outcome.restore_languages, Some(strings(&["eng", "spa"])));
        assert_eq!(coordinator.active_languages(), strings(&["afr"]));
        // The worker applies the restore asynchronously and emits
        // languagesChanged(configured, true), updating active languages.
        assert_eq!(
            coordinator.languages_changed(&strings(&["eng", "spa"]), true),
            None
        );
        assert_eq!(coordinator.active_languages(), strings(&["eng", "spa"]));
        // A second one-off recognition restores the configured languages again.
        let request = coordinator.request_recognition(true, Some("afr"));
        assert!(matches!(request, RecognitionRequest::Accepted(_)));
        let outcome = coordinator.complete_recognition("again", &strings(&["afr"]), true);
        assert_eq!(outcome.restore_languages, Some(strings(&["eng", "spa"])));
    }

    #[test]
    fn one_off_language_does_not_restore_when_active_equals_configured() {
        let mut coordinator = ready_coordinator(&["eng"]);
        let request = coordinator.request_recognition(true, Some("eng"));
        assert_eq!(
            request,
            RecognitionRequest::Accepted(StartRecognition {
                languages: strings(&["eng"]),
                one_off: true,
            })
        );
        let outcome = coordinator.complete_recognition("ok", &strings(&["eng"]), true);
        assert_eq!(outcome.restore_languages, None);
    }

    #[test]
    fn completion_success_prefers_clipboard_only_when_text_non_empty() {
        let mut coordinator = ready_coordinator(&["eng"]);
        coordinator.request_recognition(true, None);
        let outcome = coordinator.complete_recognition("", &strings(&["eng"]), true);
        assert!(outcome.signal.success);
        assert!(outcome.signal.text.is_empty());
        assert!(!outcome.copy_text);
        assert_eq!(outcome.status, OcrStatus::Ready);
    }

    #[test]
    fn completion_failure_emits_empty_signal_and_error_status() {
        let mut coordinator = ready_coordinator(&["eng"]);
        coordinator.request_recognition(true, None);
        let outcome = coordinator.complete_recognition("ignored", &strings(&["eng"]), false);
        assert!(!outcome.signal.success);
        assert!(outcome.signal.text.is_empty());
        assert!(outcome.signal.languages.is_empty());
        assert!(!outcome.copy_text);
        assert_eq!(outcome.status, OcrStatus::Error);
    }

    #[test]
    fn timeout_marks_error_and_emits_failure_signal() {
        let mut coordinator = ready_coordinator(&["eng"]);
        coordinator.request_recognition(true, None);
        let signal = coordinator.timeout();
        assert!(!signal.success);
        assert!(signal.text.is_empty());
        assert!(signal.languages.is_empty());
        assert_eq!(coordinator.status(), OcrStatus::Error);
    }

    #[test]
    fn set_languages_flow_persists_on_success_and_clears_pending_on_failure() {
        let mut coordinator = ready_coordinator(&["eng"]);
        assert_eq!(
            coordinator.set_languages_by_code(&strings(&["spa", "afr"])),
            Some(strings(&["spa", "afr"]))
        );
        assert_eq!(
            coordinator.pending_configured_languages(),
            strings(&["spa", "afr"])
        );
        assert_eq!(
            coordinator.languages_changed(&strings(&["spa", "afr"]), true),
            Some(strings(&["spa", "afr"]))
        );
        assert!(coordinator.pending_configured_languages().is_empty());
        assert_eq!(coordinator.configured_languages(), strings(&["spa", "afr"]));
        assert_eq!(coordinator.current_language_code(), "spa+afr");

        coordinator.set_languages_by_code(&strings(&["deu"]));
        assert_eq!(
            coordinator.languages_changed(&strings(&["spa", "afr"]), false),
            None
        );
        assert!(coordinator.pending_configured_languages().is_empty());
        assert_eq!(coordinator.configured_languages(), strings(&["spa", "afr"]));
    }

    #[test]
    fn set_languages_ignores_empty_or_unavailable() {
        let mut unavailable = OcrCoordinator::new();
        assert_eq!(unavailable.set_languages_by_code(&strings(&["eng"])), None);
        let mut coordinator = ready_coordinator(&["eng"]);
        assert_eq!(coordinator.set_languages_by_code(&[]), None);
        assert!(coordinator.pending_configured_languages().is_empty());
    }

    #[test]
    fn languages_changed_without_pending_only_updates_active() {
        let mut coordinator = ready_coordinator(&["eng"]);
        assert_eq!(
            coordinator.languages_changed(&strings(&["eng", "spa"]), true),
            None
        );
        assert_eq!(coordinator.active_languages(), strings(&["eng", "spa"]));
        assert_eq!(coordinator.configured_languages(), strings(&["eng"]));
    }

    #[test]
    fn config_sync_suspend_blocks_changes_until_resume() {
        let mut coordinator = ready_coordinator(&["eng"]);
        assert_eq!(
            coordinator.set_config_sync_suspended(true, &strings(&["spa"])),
            None
        );
        assert!(coordinator.is_config_sync_suspended());
        assert_eq!(
            coordinator.set_config_sync_suspended(true, &strings(&["spa"])),
            None
        );
        assert_eq!(
            coordinator.set_config_sync_suspended(false, &strings(&["spa"])),
            Some(strings(&["spa"]))
        );
        assert_eq!(
            coordinator.pending_configured_languages(),
            strings(&["spa"])
        );
        assert!(!coordinator.is_config_sync_suspended());
        assert_eq!(
            coordinator.set_config_sync_suspended(false, &strings(&["eng"])),
            None
        );
    }

    #[test]
    fn config_sync_resume_with_empty_or_same_settings_is_noop() {
        let mut coordinator = ready_coordinator(&["eng"]);
        coordinator.set_config_sync_suspended(true, &[]);
        assert_eq!(
            coordinator.set_config_sync_suspended(false, &strings(&["eng"])),
            None
        );
        assert_eq!(coordinator.set_config_sync_suspended(false, &[]), None);
        assert!(coordinator.pending_configured_languages().is_empty());
    }
}
