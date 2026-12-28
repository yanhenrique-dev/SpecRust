//! Export errors mirroring the user-facing messages of `ExportManager.cpp`
//! (English source strings; i18n wraps them in the Qt shell).

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExportError {
    #[error("Cannot save an empty screenshot image.")]
    EmptyImage,
    #[error("Cannot save screenshot. The save filename is invalid.")]
    InvalidFilename,
    #[error("Cannot save screenshot because creating the directory failed:\n{path}")]
    CreateDirectory { path: PathBuf },
    #[error("Cannot save screenshot. Error while opening file.")]
    OpenFile,
    #[error("Cannot save screenshot. Error while writing file.")]
    WriteFile,
    #[error("Cannot save screenshot. Error while writing temporary local file.")]
    TempFile,
    #[error("Cannot save screenshot because creating the remote directory failed:\n{path}")]
    CreateRemoteDirectory { path: String },
    #[error("Unable to save image. Could not upload file to remote location.")]
    RemoteUpload,
    #[error("Failed to export video: Temporary file URL must be an existing local file")]
    VideoInputMissing,
    #[error("Failed to export video: Output file URL must be a valid URL with a file name")]
    VideoOutputInvalid,
    #[error("Unable to save recording. Could not move file to location: {path}")]
    VideoSaveFailed { path: String },
    #[error("Printing failed. The printer failed to initialize.")]
    PrintInit,
    #[error("There was a problem sharing the image: {message}")]
    Share { message: String },
}

pub type ExportResult<T> = Result<T, ExportError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_match_export_manager_cpp() {
        assert_eq!(
            ExportError::EmptyImage.to_string(),
            "Cannot save an empty screenshot image."
        );
        assert_eq!(
            ExportError::InvalidFilename.to_string(),
            "Cannot save screenshot. The save filename is invalid."
        );
        assert_eq!(
            ExportError::OpenFile.to_string(),
            "Cannot save screenshot. Error while opening file."
        );
        assert_eq!(
            ExportError::WriteFile.to_string(),
            "Cannot save screenshot. Error while writing file."
        );
        assert_eq!(
            ExportError::TempFile.to_string(),
            "Cannot save screenshot. Error while writing temporary local file."
        );
        assert_eq!(
            ExportError::RemoteUpload.to_string(),
            "Unable to save image. Could not upload file to remote location."
        );
        assert_eq!(
            ExportError::CreateDirectory {
                path: PathBuf::from("/tmp/x")
            }
            .to_string(),
            "Cannot save screenshot because creating the directory failed:\n/tmp/x"
        );
        assert_eq!(
            ExportError::VideoInputMissing.to_string(),
            "Failed to export video: Temporary file URL must be an existing local file"
        );
        assert_eq!(
            ExportError::VideoOutputInvalid.to_string(),
            "Failed to export video: Output file URL must be a valid URL with a file name"
        );
        assert_eq!(
            ExportError::VideoSaveFailed {
                path: "file:///tmp/a.webm".into()
            }
            .to_string(),
            "Unable to save recording. Could not move file to location: file:///tmp/a.webm"
        );
        assert_eq!(
            ExportError::PrintInit.to_string(),
            "Printing failed. The printer failed to initialize."
        );
        assert_eq!(
            ExportError::Share {
                message: "boom".into()
            }
            .to_string(),
            "There was a problem sharing the image: boom"
        );
    }
}
