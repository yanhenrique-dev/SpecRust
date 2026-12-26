use std::fmt;
use std::path::PathBuf;

use spectacle_record::{RecordingMode, VideoFormat};

/// Errors mirrored from `VideoPlatformWayland` / `SpectacleCore` messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordError {
    NoRecordingMode,
    BackendUnavailable(String),
    Cancelled(RecordingMode),
    SelectScreenFailed(String),
    SelectWindowFailed(String),
    NoScreenContainedCursor,
    NoWindowFound,
    SelectionNotSupported,
    NonLocalOutputUrl,
    UnableToCreateFolder(PathBuf),
    UnsupportedOutputFormat(PathBuf),
    StreamFailed(String),
    StreamClosed(RecordingMode),
    EncoderUnavailable(VideoFormat),
    Recorder(String),
}

impl RecordError {
    pub fn backend_unavailable() -> Self {
        Self::BackendUnavailable("KWin Screencasting is not available.".to_string())
    }
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRecordingMode => write!(f, "Recording canceled: No recording mode"),
            Self::BackendUnavailable(message) => write!(f, "{message}"),
            Self::Cancelled(mode) => match mode {
                RecordingMode::Screen => write!(f, "Screen recording canceled"),
                RecordingMode::Window => write!(f, "Window recording canceled"),
                RecordingMode::Region => write!(f, "Recording canceled"),
            },
            Self::SelectScreenFailed(message) => {
                write!(f, "Failed to select screen: {message}")
            }
            Self::SelectWindowFailed(message) => {
                write!(f, "Failed to select window: {message}")
            }
            Self::NoScreenContainedCursor => write!(
                f,
                "Failed to select screen: No screen contained the mouse cursor position"
            ),
            Self::NoWindowFound => write!(f, "Failed to select window: No window found"),
            Self::SelectionNotSupported => {
                write!(f, "Failed to select screen or window for this mode")
            }
            Self::NonLocalOutputUrl => {
                write!(f, "Failed to record: File URL is not a local file")
            }
            Self::UnableToCreateFolder(path) => write!(
                f,
                "Failed to record: Unable to create folder ({})",
                path.display()
            ),
            Self::UnsupportedOutputFormat(path) => write!(
                f,
                "Failed to record: Unsupported video format ({})",
                path.display()
            ),
            Self::StreamFailed(message) => write!(f, "{message}"),
            Self::StreamClosed(RecordingMode::Screen) => write!(
                f,
                "The stream closed because the target screen changed in a way that disrupted the recording."
            ),
            Self::StreamClosed(RecordingMode::Window) => write!(
                f,
                "The stream closed because the target window changed in a way that disrupted the recording."
            ),
            Self::StreamClosed(RecordingMode::Region) => write!(
                f,
                "The stream closed because a screen containing the target region changed in a way that disrupted the recording."
            ),
            Self::EncoderUnavailable(format) => write!(
                f,
                "Failed to record: No encoder available for {}",
                format.extension()
            ),
            Self::Recorder(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for RecordError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_match_upstream_where_specified() {
        assert_eq!(
            RecordError::NoRecordingMode.to_string(),
            "Recording canceled: No recording mode"
        );
        assert_eq!(
            RecordError::NoScreenContainedCursor.to_string(),
            "Failed to select screen: No screen contained the mouse cursor position"
        );
        assert_eq!(
            RecordError::NoWindowFound.to_string(),
            "Failed to select window: No window found"
        );
        assert_eq!(
            RecordError::Cancelled(RecordingMode::Screen).to_string(),
            "Screen recording canceled"
        );
        assert_eq!(
            RecordError::Cancelled(RecordingMode::Window).to_string(),
            "Window recording canceled"
        );
        assert_eq!(
            RecordError::UnableToCreateFolder(PathBuf::from("/tmp/x")).to_string(),
            "Failed to record: Unable to create folder (/tmp/x)"
        );
    }

    #[test]
    fn stream_closed_messages_are_mode_specific() {
        assert!(
            RecordError::StreamClosed(RecordingMode::Screen)
                .to_string()
                .contains("target screen changed")
        );
        assert!(
            RecordError::StreamClosed(RecordingMode::Window)
                .to_string()
                .contains("target window changed")
        );
        assert!(
            RecordError::StreamClosed(RecordingMode::Region)
                .to_string()
                .contains("screen containing the target region changed")
        );
    }
}
