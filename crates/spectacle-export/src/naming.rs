//! Filename helpers from `ExportManager.cpp`: `truncatedFilename`,
//! `autoIncrementFilename` and `getAutosaveFilename`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use spectacle_domain::filename_engine::{DateTimeFormatter, format_filename};

/// `ExportManager::Private::maxLength` (255 - 20 counter - 5 extension).
pub const MAX_FILENAME_LEN: usize = 230;

/// `ExportManager::Private::truncatedFilename` (Qt truncates UTF-16 code
/// units; kept as Unicode scalar values for valid UTF-8, like the domain
/// filename engine).
pub fn truncated_filename(filename: &str) -> String {
    filename.chars().take(MAX_FILENAME_LEN).collect()
}

fn overflow_counter() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::from(d.subsec_nanos()) % 10_000)
        .unwrap_or(0)
}

/// `autoIncrementFilename(baseName, extension, isFileNameUsed)`:
/// `base.ext`, then `base-1.ext`, `base-2.ext`, … up to `u64::MAX`.
pub fn auto_increment_filename(
    base_name: &str,
    extension: &str,
    exists: &mut dyn FnMut(&str) -> bool,
) -> String {
    let base = truncated_filename(base_name);
    let first = format!("{base}.{extension}");
    if !exists(&first) {
        return first;
    }
    for i in 1..u64::MAX {
        let candidate = format!("{base}-{i}.{extension}");
        if !exists(&candidate) {
            return candidate;
        }
    }
    let overflow = format!("{base}-OVERFLOW-{}", overflow_counter());
    format!("{}.{extension}", truncated_filename(&overflow))
}

/// `ExportManager::getAutosaveFilename()` given the already-resolved base
/// directory (the shell creates it with `ensure_location_exists` first).
///
/// Mirrors the C++ sequence: format filename with the template and save
/// location, join with the base dir, append `preferredImageFormat` lowercased
/// and auto-increment on collisions.
#[allow(clippy::too_many_arguments)]
pub fn autosave_filename(
    base_dir: &Path,
    name_template: &str,
    timestamp: Option<DateTime<Utc>>,
    window_title: Option<&str>,
    preferred_format: &str,
    formatter: &dyn DateTimeFormatter,
    list_files: &mut dyn FnMut(&Path) -> Vec<String>,
    exists: &mut dyn FnMut(&Path) -> bool,
) -> PathBuf {
    let filename = format_filename(
        name_template,
        timestamp,
        window_title,
        Some(base_dir),
        formatter,
        list_files,
    );
    let base_path = base_dir.join(filename);
    let base_string = base_path.to_string_lossy().into_owned();
    let extension = preferred_format
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let candidate = auto_increment_filename(&base_string, &extension, &mut |value| {
        exists(Path::new(value))
    });
    PathBuf::from(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use spectacle_domain::EnglishDateTimeFormatter;
    use std::collections::HashSet;

    fn ts() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 25, 14, 5, 9).unwrap()
    }

    #[test]
    fn truncates_to_230_chars() {
        assert_eq!(truncated_filename(&"A".repeat(300)), "A".repeat(230));
        assert_eq!(truncated_filename("short"), "short");
    }

    #[test]
    fn auto_increment_starts_at_base_and_uses_hyphen_counter() {
        let mut used = HashSet::<String>::new();
        used.insert("/tmp/Screenshot.png".to_string());
        let first = {
            let mut exists = |candidate: &str| used.contains(candidate);
            auto_increment_filename("/tmp/Screenshot", "png", &mut exists)
        };
        assert_eq!(first, "/tmp/Screenshot-1.png");
        used.insert("/tmp/Screenshot-1.png".to_string());
        let second = {
            let mut exists = |candidate: &str| used.contains(candidate);
            auto_increment_filename("/tmp/Screenshot", "png", &mut exists)
        };
        assert_eq!(second, "/tmp/Screenshot-2.png");
        let other = {
            let mut exists = |candidate: &str| used.contains(candidate);
            auto_increment_filename("/tmp/Other", "jpg", &mut exists)
        };
        assert_eq!(other, "/tmp/Other.jpg");
    }

    #[test]
    fn auto_increment_truncates_long_base_before_appending_counter() {
        let long = format!("/tmp/{}", "B".repeat(300));
        let mut never = |_candidate: &str| false;
        let out = auto_increment_filename(&long, "png", &mut never);
        let base = out
            .strip_prefix("/tmp/")
            .unwrap()
            .strip_suffix(".png")
            .unwrap();
        assert_eq!(base.len(), 230 - "/tmp/".len());
        assert_eq!(
            auto_increment_filename("x", "png", &mut |c| c == "x.png"),
            "x-1.png"
        );
    }

    #[test]
    fn autosave_filename_formats_and_increments_on_collision() {
        let dir = Path::new("/home/user/Pictures/Screenshots");
        let mut files = |_p: &Path| Vec::<String>::new();
        let mut exists = |_p: &Path| false;
        let path = autosave_filename(
            dir,
            "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>",
            Some(ts()),
            None,
            "png",
            &EnglishDateTimeFormatter,
            &mut files,
            &mut exists,
        );
        assert_eq!(
            path,
            PathBuf::from("/home/user/Pictures/Screenshots/Screenshot_20261225_140509.png")
        );

        // Collision: base-1.ext and preferred format lowercased.
        let mut exists = |p: &Path| {
            p == Path::new("/home/user/Pictures/Screenshots/Screenshot_20261225_140509.jpeg")
        };
        let path = autosave_filename(
            dir,
            "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>",
            Some(ts()),
            None,
            "JPEG",
            &EnglishDateTimeFormatter,
            &mut files,
            &mut exists,
        );
        assert_eq!(
            path,
            PathBuf::from("/home/user/Pictures/Screenshots/Screenshot_20261225_140509-1.jpeg")
        );
    }

    #[test]
    fn autosave_filename_passes_save_location_to_sequential_numbering() {
        let dir = Path::new("/tmp/base");
        let mut queried: Vec<PathBuf> = Vec::new();
        let mut files = |p: &Path| {
            queried.push(p.to_path_buf());
            vec!["shot_7.png".to_string()]
        };
        let mut exists = |_p: &Path| false;
        let path = autosave_filename(
            dir,
            "shot_<#>.png",
            None,
            None,
            "png",
            &EnglishDateTimeFormatter,
            &mut files,
            &mut exists,
        );
        assert_eq!(queried, vec![PathBuf::from("/tmp/base")]);
        assert_eq!(path, PathBuf::from("/tmp/base/shot_8.png.png"));
    }
}
