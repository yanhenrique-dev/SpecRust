//! Temporary export workspace (`$TMPDIR/Spectacle.XXXXXX`) with lockfile and
//! cleanup of old unlocked directories, ported from
//! `ExportManager::temporaryDir` / `removeUnlockedDirs` / `tempSave`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::format::image_file_suffix;
use crate::naming::auto_increment_filename;

const WORKSPACE_PREFIX: &str = "Spectacle.";
const LOCK_FILE: &str = "lockfile";
const SUFFIX_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

pub struct TempWorkspace {
    path: PathBuf,
    _lock_file: File,
}

impl TempWorkspace {
    /// Create `Spectacle.XXXXXX` under `temp_root`, locking it with `lockfile`
    /// and cleaning old unlocked `Spectacle.??????` directories first.
    pub fn create_in(temp_root: &Path) -> io::Result<Self> {
        fs::create_dir_all(temp_root)?;
        cleanup_old_unlocked(temp_root);
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            ^ u64::from(std::process::id());
        for attempt in 0..1024u64 {
            let name = format!("{WORKSPACE_PREFIX}{}", random_suffix(seed ^ attempt));
            let path = temp_root.join(name);
            match create_private_dir(&path) {
                Ok(()) => {
                    let lock_path = path.join(LOCK_FILE);
                    let mut lock = open_lock_file(&lock_path, true)?;
                    let _ = writeln!(lock, "{}", std::process::id());
                    return Ok(Self {
                        path,
                        _lock_file: lock,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create temporary workspace",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Compute the candidate file path for `tempSave()` inside this workspace.
    /// The formatted filename's directories are stripped (like
    /// `QUrl::fromLocalFile(...).fileName()`), the suffix comes from MIME/file
    /// extension (falling back to `preferred_format`) and collisions are
    /// checked against the names already used in this session.
    pub fn temp_save_path(
        &self,
        formatted_filename: &str,
        preferred_format: &str,
        used_names: &[PathBuf],
    ) -> PathBuf {
        let file_name = Path::new(formatted_filename)
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("Screenshot"));
        let base_path = self.path.join(file_name);
        let suffix = image_file_suffix(&base_path, preferred_format);
        let base_string = base_path.to_string_lossy().into_owned();
        let candidate = auto_increment_filename(&base_string, &suffix, &mut |value| {
            let candidate = Path::new(value);
            used_names.iter().any(|used| used == candidate)
        });
        PathBuf::from(candidate)
    }
}

fn random_suffix(mut state: u64) -> String {
    if state == 0 {
        state = 0x9E37_79B9_7F4A_7C15;
    }
    let mut out = String::with_capacity(6);
    for _ in 0..6 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let idx = ((state >> 33) as usize) % SUFFIX_ALPHABET.len();
        out.push(SUFFIX_ALPHABET[idx] as char);
    }
    out
}

#[cfg(unix)]
fn create_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

fn open_lock_file(path: &Path, create_new: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(create_new);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn process_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        // Conservatively assume a lock with a PID is alive elsewhere.
        true
    }
}

/// Port of `removeUnlockedDirs`: removes stale `Spectacle.??????` dirs under
/// `temp_root` whose lockfile is absent, stale (PID gone) or free to acquire.
/// Returns the number of directories removed.
pub fn cleanup_old_unlocked(temp_root: &Path) -> usize {
    let Ok(entries) = fs::read_dir(temp_root) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(WORKSPACE_PREFIX) || name.len() != WORKSPACE_PREFIX.len() + 6 {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let dir = entry.path();
        let lock_path = dir.join(LOCK_FILE);
        let mut locked = false;
        match open_lock_file(&lock_path, true) {
            Ok(file) => {
                // We acquired the lock; remove it and the directory (unlock).
                drop(file);
                let _ = fs::remove_file(&lock_path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let stale = fs::read_to_string(&lock_path)
                    .ok()
                    .and_then(|text| text.trim().parse::<i32>().ok())
                    .is_some_and(|pid| !process_alive(pid));
                if stale {
                    let _ = fs::remove_file(&lock_path);
                    if let Ok(file) = open_lock_file(&lock_path, true) {
                        drop(file);
                        let _ = fs::remove_file(&lock_path);
                    } else {
                        locked = true;
                    }
                } else {
                    locked = true;
                }
            }
            Err(_) => locked = true,
        }
        if !locked && fs::remove_dir_all(&dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_locked_spectacle_directory() {
        let root = tempfile::tempdir().unwrap();
        let workspace = TempWorkspace::create_in(root.path()).unwrap();
        let name = workspace.path().file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("Spectacle."));
        assert_eq!(name.len(), "Spectacle.".len() + 6);
        assert!(workspace.path().is_dir());
        assert!(workspace.path().join("lockfile").exists());
        let lock_text = fs::read_to_string(workspace.path().join("lockfile")).unwrap();
        assert_eq!(lock_text.trim().parse::<u32>().unwrap(), std::process::id());
    }

    #[test]
    fn cleanup_removes_unlocked_and_stale_but_keeps_active() {
        let root = tempfile::tempdir().unwrap();
        let active = TempWorkspace::create_in(root.path()).unwrap();
        let unlocked = root.path().join("Spectacle.AAAAAA");
        fs::create_dir(&unlocked).unwrap();
        let maybe_stale = root.path().join("Spectacle.BBBBBB");
        fs::create_dir(&maybe_stale).unwrap();
        // PID 0 is never alive: stale lock must be cleaned.
        fs::write(maybe_stale.join("lockfile"), "0\n").unwrap();
        let other = root.path().join("Spectacle.CCCCCC");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("lockfile"), format!("{}\n", std::process::id())).unwrap();
        let unrelated = root.path().join("NotSpectacle");
        fs::create_dir(&unrelated).unwrap();

        let removed = cleanup_old_unlocked(root.path());
        assert_eq!(removed, 2);
        assert!(!unlocked.exists());
        assert!(!maybe_stale.exists());
        assert!(active.path().exists());
        assert!(other.exists());
        assert!(unrelated.exists());
    }

    #[test]
    fn temp_save_path_strips_dirs_appends_suffix_and_increments() {
        let root = tempfile::tempdir().unwrap();
        let workspace = TempWorkspace::create_in(root.path()).unwrap();
        let first = workspace.temp_save_path("sub/dir/Screenshot_1", "png", &[]);
        assert_eq!(first, workspace.path().join("Screenshot_1.png"));
        let used = vec![first.clone()];
        let second = workspace.temp_save_path("sub/dir/Screenshot_1", "png", &used);
        assert_eq!(second, workspace.path().join("Screenshot_1-1.png"));
        let jpeg = workspace.temp_save_path("Screenshot_2.png", "jpeg", &[]);
        assert_eq!(jpeg, workspace.path().join("Screenshot_2.png.png"));
        let noext = workspace.temp_save_path("Screenshot_3", "JPEG", &[]);
        assert_eq!(noext, workspace.path().join("Screenshot_3.jpeg"));
    }
}
