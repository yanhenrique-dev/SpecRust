use thiserror::Error;

/// Typed domain errors. User-facing text is resolved by the presentation layer
/// (KI18n / message ids) so this crate stays independent from Qt.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum DomainError {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("unsupported operation: {0}")]
    Unsupported(String),
    #[error("capture backend unavailable")]
    BackendUnavailable,
    #[error("capture failed: {0}")]
    CaptureFailed(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error("save failed: {0}")]
    SaveFailed(String),
    #[error("recording failed: {0}")]
    RecordingFailed(String),
    #[error("screen recording is not available on X11")]
    RecordingUnavailableX11,
    #[error("ocr is not available")]
    OcrUnavailable,
    #[error("ocr timed out")]
    OcrTimeout,
    #[error("invalid ocr language: {0}")]
    InvalidLanguage(String),
}
