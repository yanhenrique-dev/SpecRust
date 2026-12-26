//! Output format selection and directory creation (REC-17/18 helpers).

use std::fs;
use std::path::Path;

use spectacle_record::{VideoFormat, format_for_output};

use crate::error::RecordError;

/// Use the output path extension when it is a recognized video extension;
/// otherwise the preferred format is used when no path is supplied.
pub fn resolve_output_format(
    preferred: VideoFormat,
    output_path: &Path,
) -> Result<VideoFormat, RecordError> {
    if output_path.as_os_str().is_empty() {
        return Ok(preferred);
    }
    let path = output_path.to_string_lossy();
    format_for_output(preferred, Some(path.as_ref()))
        .ok_or_else(|| RecordError::UnsupportedOutputFormat(output_path.to_path_buf()))
}

/// `VideoPlatformWayland::mkDirPath`: create the file's parent directory.
pub fn ensure_output_directory(output_path: &Path) -> Result<(), RecordError> {
    let Some(parent) = output_path.parent() else {
        return Ok(());
    };
    if parent.as_os_str().is_empty() || parent.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(parent).map_err(|_| RecordError::UnableToCreateFolder(parent.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_extension_selects_format() {
        assert_eq!(
            resolve_output_format(VideoFormat::WebmVp9, Path::new("/tmp/out.MP4")).unwrap(),
            VideoFormat::Mp4H264
        );
        assert_eq!(
            resolve_output_format(VideoFormat::Mp4H264, Path::new("/tmp/out.webm")).unwrap(),
            VideoFormat::WebmVp9
        );
        assert_eq!(
            resolve_output_format(VideoFormat::WebP, Path::new("")).unwrap(),
            VideoFormat::WebP
        );
    }

    #[test]
    fn unknown_output_extension_fails() {
        let err =
            resolve_output_format(VideoFormat::WebmVp9, Path::new("/tmp/out.mkv")).unwrap_err();
        assert!(matches!(err, RecordError::UnsupportedOutputFormat(_)));
        assert!(err.to_string().contains("out.mkv"));
    }

    #[test]
    fn ensure_output_directory_creates_nested_parents() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a/b/c/out.webm");
        ensure_output_directory(&target).unwrap();
        assert!(dir.path().join("a/b/c").is_dir());
        // Existing directory and relative filename without parent are fine.
        ensure_output_directory(&target).unwrap();
        ensure_output_directory(Path::new("out.webm")).unwrap();
    }

    #[test]
    fn ensure_output_directory_reports_create_failure() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("not-a-directory");
        fs::write(&file, b"x").unwrap();
        let target = file.join("out.webm");
        let err = ensure_output_directory(&target).unwrap_err();
        assert_eq!(err, RecordError::UnableToCreateFolder(file));
        assert_eq!(
            err.to_string(),
            format!(
                "Failed to record: Unable to create folder ({})",
                dir.path().join("not-a-directory").display()
            )
        );
    }
}
