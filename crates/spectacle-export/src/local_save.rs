//! Local save helpers: directory creation, atomic write (QSaveFile) and
//! permission handling for temp screenshots.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use spectacle_config::settings::file_url_to_path;

use crate::error::{ExportError, ExportResult};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Lexical `QDir::cleanPath`: collapses duplicate separators, `.` and `..`.
pub fn clean_path(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    result.push("..");
                }
            }
            other => result.push(other.as_os_str()),
        }
    }
    if result.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        result
    }
}

/// `ensureDefaultLocationExists(url)`: resolves the config `file://…` value,
/// cleans it and creates the directory if missing.
pub fn ensure_location_exists(location: &str) -> io::Result<PathBuf> {
    let path = clean_path(&file_url_to_path(location));
    fs::create_dir_all(&path)?;
    Ok(path)
}

/// Create the parent directory of `path` (if needed), returning a
/// `CreateDirectory` error with the directory path as in `localSave`.
pub fn create_parent_directory(path: &Path) -> ExportResult<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|_| ExportError::CreateDirectory {
        path: parent.to_path_buf(),
    })
}

fn unique_temp_path(parent: &Path, file_name: &str) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    for attempt in 0..1000u64 {
        let candidate = parent.join(format!(
            ".{file_name}.spectacle-tmp-{pid}-{counter}-{nanos}-{attempt}"
        ));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(
        ".{file_name}.spectacle-tmp-{pid}-{counter}-overflow"
    ))
}

/// Atomic local write equivalent to `QSaveFile`: create/write a temp file in
/// the destination directory, fsync and rename over the target. Preserves the
/// previous file on failure and reports the C++ error categories.
pub fn write_local_file_atomic(path: &Path, bytes: &[u8]) -> ExportResult<()> {
    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return Err(ExportError::InvalidFilename);
    };
    if file_name.is_empty() {
        return Err(ExportError::InvalidFilename);
    }
    create_parent_directory(path)?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temp_path = unique_temp_path(parent, file_name);
    let result = (|| -> ExportResult<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|_| ExportError::OpenFile)?;
        file.write_all(bytes).map_err(|_| ExportError::WriteFile)?;
        file.sync_all().map_err(|_| ExportError::WriteFile)?;
        drop(file);
        fs::rename(&temp_path, path).map_err(|_| ExportError::WriteFile)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

/// `tempSave()` write step: atomic local write followed by
/// `QFile::setPermissions(QFile::ReadUser)` (0400 on Unix); errors map to
/// "temporary local file" message.
pub fn write_temp_file(path: &Path, bytes: &[u8]) -> ExportResult<()> {
    write_local_file_atomic(path, bytes).map_err(|error| match error {
        ExportError::InvalidFilename => ExportError::TempFile,
        other => other,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o400));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_path_matches_qdir_clean_path() {
        assert_eq!(clean_path(Path::new("/a//b/./c")), PathBuf::from("/a/b/c"));
        assert_eq!(clean_path(Path::new("/a/b/../c")), PathBuf::from("/a/c"));
        assert_eq!(clean_path(Path::new("a/./b")), PathBuf::from("a/b"));
    }

    #[test]
    fn ensure_location_creates_missing_directory() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("Pictures/Screenshots");
        let url = spectacle_config::settings::path_to_file_url(&target);
        let resolved = ensure_location_exists(&url).unwrap();
        assert_eq!(resolved, target);
        assert!(target.is_dir());
    }

    #[test]
    fn atomic_write_creates_directories_and_overwrites() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("nested/dir/out.png");
        write_local_file_atomic(&target, b"first").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"first");
        write_local_file_atomic(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        // No leftover temp files in the directory.
        let entries: Vec<String> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["out.png".to_string()]);
    }

    #[test]
    fn create_directory_failure_reports_directory_path() {
        let root = tempfile::tempdir().unwrap();
        let blocking_file = root.path().join("blocker");
        fs::write(&blocking_file, b"x").unwrap();
        let target = blocking_file.join("sub/out.png");
        let error = write_local_file_atomic(&target, b"data").unwrap_err();
        assert_eq!(
            error,
            ExportError::CreateDirectory {
                path: blocking_file.join("sub")
            }
        );
    }

    #[test]
    fn invalid_filename_is_rejected() {
        assert_eq!(
            write_local_file_atomic(Path::new("/"), b"x").unwrap_err(),
            ExportError::InvalidFilename
        );
    }

    #[test]
    fn temp_file_is_atomic_and_readonly_on_unix() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("Spectacle.ABC123/Screenshot.png");
        write_temp_file(&target, b"png-bytes").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"png-bytes");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o400);
        }
    }
}
