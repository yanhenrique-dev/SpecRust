//! Stateful export session mirroring `ExportManager::Private` state that is
//! independent of Qt/IO: current image presence, timestamp, temp file reuse,
//! used temp names, `imageSavedNotInTemp`, and image export planning.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use spectacle_config::Settings;
use spectacle_domain::ExportAction;

use crate::actions::should_copy_path;
use crate::error::{ExportError, ExportResult};
use crate::format::{can_share_encoded_data, image_file_suffix};
use crate::naming::autosave_filename;
use crate::temp_workspace::TempWorkspace;
use spectacle_domain::filename_engine::DateTimeFormatter;

/// Port of the relevant `ExportManager::Private` state.
#[derive(Debug, Default)]
pub struct ExportSession {
    image_present: bool,
    image_saved_not_in_temp: bool,
    timestamp: Option<DateTime<Utc>>,
    temp_file: Option<PathBuf>,
    used_temp_file_names: Vec<PathBuf>,
}

/// Resolved plan for one `exportImage` pass (after Save As resolution).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageExportPlan {
    pub actions: ExportAction,
    pub save_path: Option<PathBuf>,
    pub save_suffix: Option<String>,
    pub reuse_saved_bytes_for_clipboard: bool,
    pub copy_image: bool,
    pub copy_path: Option<PathBuf>,
    pub copy_path_uses_temp: bool,
}

impl ExportSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn image_present(&self) -> bool {
        self.image_present
    }

    pub fn image_saved_not_in_temp(&self) -> bool {
        self.image_saved_not_in_temp
    }

    pub fn timestamp(&self) -> Option<DateTime<Utc>> {
        self.timestamp
    }

    pub fn temp_file(&self) -> Option<&Path> {
        self.temp_file.as_deref()
    }

    pub fn used_temp_file_names(&self) -> &[PathBuf] {
        &self.used_temp_file_names
    }

    /// `setImage`: a new image invalidates the saved temp file (returned so
    /// the caller can delete it) and marks the image unsaved.
    pub fn set_new_image(&mut self, present: bool) -> Option<PathBuf> {
        self.image_present = present;
        let old_temp = self.temp_file.take();
        if let Some(path) = &old_temp {
            self.used_temp_file_names.push(path.clone());
        }
        self.image_saved_not_in_temp = false;
        old_temp
    }

    /// Variant that also deletes the previous temp file immediately, matching
    /// `ExportManager::setImage` (`QFile::remove`).
    pub fn set_new_image_and_remove(&mut self, present: bool) -> ExportResult<()> {
        if let Some(path) = self.set_new_image(present)
            && path.exists()
        {
            fs::remove_file(&path).map_err(|_| ExportError::TempFile)?;
        }
        Ok(())
    }

    pub fn update_timestamp(&mut self, now: DateTime<Utc>) {
        self.timestamp = Some(now);
    }

    pub fn set_timestamp(&mut self, timestamp: Option<DateTime<Utc>>) {
        self.timestamp = timestamp;
    }

    /// Marks that the current image is now saved outside the temp directory
    /// (called after a successful `save()`).
    pub fn mark_saved_not_in_temp(&mut self) {
        self.image_saved_not_in_temp = true;
    }

    /// `tempSave()` reuse rule: if the current temp file still exists, reuse
    /// it; otherwise mark it as used and return `None` so the caller computes
    /// a new path with [`Self::new_temp_path`].
    pub fn reusable_temp_file(&mut self) -> Option<PathBuf> {
        if let Some(path) = &self.temp_file
            && path.exists()
        {
            return Some(path.clone());
        }
        if let Some(path) = self.temp_file.take() {
            self.used_temp_file_names.push(path);
        }
        None
    }

    /// Compute the next `tempSave()` path for the current image/settings.
    #[allow(clippy::too_many_arguments)]
    pub fn new_temp_path(
        &mut self,
        workspace: &TempWorkspace,
        settings: &Settings,
        window_title: Option<&str>,
        formatter: &dyn DateTimeFormatter,
        list_files: &mut dyn FnMut(&Path) -> Vec<String>,
    ) -> PathBuf {
        let formatted = spectacle_domain::format_filename(
            &settings.image_save.image_filename_template,
            self.timestamp,
            window_title,
            Some(Path::new(&spectacle_config::settings::file_url_to_path(
                &settings.image_save.image_save_location,
            ))),
            formatter,
            list_files,
        );
        workspace.temp_save_path(
            &formatted,
            &settings.image_save.preferred_image_format,
            &self.used_temp_file_names,
        )
    }

    /// Record a committed temp file (`tempSave` stores the URL after commit).
    pub fn set_temp_file(&mut self, path: Option<PathBuf>) {
        self.temp_file = path;
    }

    /// `getAutosaveFilename()` equivalent using the session timestamp.
    #[allow(clippy::too_many_arguments)]
    pub fn autosave_path(
        &self,
        base_dir: &Path,
        settings: &Settings,
        window_title: Option<&str>,
        formatter: &dyn DateTimeFormatter,
        list_files: &mut dyn FnMut(&Path) -> Vec<String>,
        exists: &mut dyn FnMut(&Path) -> bool,
    ) -> PathBuf {
        autosave_filename(
            base_dir,
            &settings.image_save.image_filename_template,
            self.timestamp,
            window_title,
            &settings.image_save.preferred_image_format,
            formatter,
            list_files,
            exists,
        )
    }

    /// Empty image validation from `exportImage`:
    /// `saveImage.isNull() && actions & (Save | SaveAs | CopyImage)`.
    pub fn validate_image(&self, actions: ExportAction) -> ExportResult<()> {
        let needs_image = ExportAction::ANY_SAVE | ExportAction::COPY_IMAGE;
        if !self.image_present && actions.intersects(needs_image) {
            Err(ExportError::EmptyImage)
        } else {
            Ok(())
        }
    }

    /// Pure resolution of an `exportImage(actions, url)` pass (SaveAs already
    /// resolved to Save/SaveAs=false by the dialog flow).
    ///
    /// * `explicit_path`: explicit output URL/path (`None` → autosave).
    /// * `autosave`: called only if Save requires a generated path.
    /// * `temp_save`: called only if CopyPath needs a temp path.
    /// * `clipboard_has_same_image`: simulates the `KSystemClipboard` dedupe.
    /// * `last_image_save_location`: config value used by CopyImage/CopyPath
    ///   when the image was already saved outside temp.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_image_export(
        &self,
        actions: ExportAction,
        explicit_path: Option<&Path>,
        settings: &Settings,
        clipboard_has_same_image: bool,
        last_image_save_location: Option<&Path>,
        autosave: impl FnOnce() -> PathBuf,
        temp_save: impl FnOnce() -> PathBuf,
    ) -> ExportResult<ImageExportPlan> {
        self.validate_image(actions)?;
        let preferred_format = settings.image_save.preferred_image_format.as_str();
        let save_requested = actions.intersects(ExportAction::ANY_SAVE);
        let mut resolved_url = explicit_path.map(Path::to_path_buf);
        let mut save_path = None;
        let mut save_suffix = None;
        let mut saved = false;
        if save_requested {
            let path = resolved_url.get_or_insert_with(autosave).clone();
            let suffix = image_file_suffix(&path, preferred_format);
            save_suffix = Some(suffix);
            save_path = Some(path);
            saved = true;
        }
        let mut copy_image = actions.contains(ExportAction::COPY_IMAGE);
        if copy_image && clipboard_has_same_image {
            copy_image = false;
        }
        if copy_image && resolved_url.is_none() && self.image_saved_not_in_temp {
            resolved_url = last_image_save_location.map(Path::to_path_buf);
        }
        let copy_path_wanted = should_copy_path(actions, saved, settings.general.clipboard_group);
        let mut copy_path = None;
        let mut copy_path_uses_temp = false;
        if copy_path_wanted {
            if let Some(path) = resolved_url.clone().or_else(|| save_path.clone()) {
                copy_path = Some(path);
            } else if self.image_saved_not_in_temp {
                copy_path = last_image_save_location.map(Path::to_path_buf);
            } else {
                copy_path = Some(temp_save());
                copy_path_uses_temp = true;
            }
        }
        let reuse_saved_bytes_for_clipboard = save_suffix.as_deref().is_some_and(|suffix| {
            actions.contains(ExportAction::COPY_IMAGE)
                && can_share_encoded_data(suffix, preferred_format)
        });
        Ok(ImageExportPlan {
            actions,
            save_path,
            save_suffix,
            reuse_saved_bytes_for_clipboard,
            copy_image,
            copy_path,
            copy_path_uses_temp,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use spectacle_config::{ClipboardGroup, DefaultLocations, Settings};
    use spectacle_domain::EnglishDateTimeFormatter;

    fn settings() -> Settings {
        Settings::defaults(&DefaultLocations::new("/tmp/Pictures", "/tmp/Videos"))
    }

    fn ts() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 25, 14, 5, 9).unwrap()
    }

    #[test]
    fn new_image_discards_temp_and_marks_unsaved() {
        let mut session = ExportSession::new();
        session.set_new_image(true);
        session.mark_saved_not_in_temp();
        session.set_temp_file(Some(PathBuf::from("/tmp/Spectacle.AAAAAA/Screenshot.png")));
        let old = session.set_new_image(true);
        assert_eq!(
            old,
            Some(PathBuf::from("/tmp/Spectacle.AAAAAA/Screenshot.png"))
        );
        assert!(!session.image_saved_not_in_temp());
        assert_eq!(session.used_temp_file_names().len(), 1);
        assert!(session.temp_file().is_none());
    }

    #[test]
    fn set_new_image_and_remove_deletes_old_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join("Screenshot.png");
        std::fs::write(&temp, b"x").unwrap();
        let mut session = ExportSession::new();
        session.set_new_image(true);
        session.set_temp_file(Some(temp.clone()));
        session.set_new_image_and_remove(true).unwrap();
        assert!(!temp.exists());
    }

    #[test]
    fn reusable_temp_file_checks_existence() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join("Screenshot.png");
        std::fs::write(&temp, b"x").unwrap();
        let mut session = ExportSession::new();
        session.set_new_image(true);
        session.set_temp_file(Some(temp.clone()));
        assert_eq!(session.reusable_temp_file(), Some(temp.clone()));
        std::fs::remove_file(&temp).unwrap();
        assert_eq!(session.reusable_temp_file(), None);
        assert_eq!(session.used_temp_file_names(), &[temp]);
    }

    #[test]
    fn timestamp_update_and_autosave_path() {
        let mut session = ExportSession::new();
        session.set_new_image(true);
        session.update_timestamp(ts());
        assert_eq!(session.timestamp(), Some(ts()));
        let mut settings = settings();
        settings.image_save.image_filename_template =
            "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>".into();
        let mut files = |_p: &Path| Vec::<String>::new();
        let mut exists = |_p: &Path| false;
        let path = session.autosave_path(
            Path::new("/tmp/Pictures/Screenshots"),
            &settings,
            None,
            &EnglishDateTimeFormatter,
            &mut files,
            &mut exists,
        );
        assert_eq!(
            path,
            PathBuf::from("/tmp/Pictures/Screenshots/Screenshot_20261225_140509.png")
        );
    }

    #[test]
    fn empty_image_is_export_error_for_save_and_copy_image_only() {
        let session = ExportSession::new();
        assert_eq!(
            session.validate_image(ExportAction::SAVE),
            Err(ExportError::EmptyImage)
        );
        assert_eq!(
            session.validate_image(ExportAction::COPY_IMAGE),
            Err(ExportError::EmptyImage)
        );
        assert_eq!(
            session.validate_image(ExportAction::SAVE | ExportAction::COPY_PATH),
            Err(ExportError::EmptyImage)
        );
        assert_eq!(session.validate_image(ExportAction::COPY_PATH), Ok(()));
        assert_eq!(session.validate_image(ExportAction::NONE), Ok(()));
    }

    #[test]
    fn plan_save_generates_autosave_path_when_url_missing() {
        let mut session = ExportSession::new();
        session.set_new_image(true);
        let settings = settings();
        let plan = session
            .plan_image_export(
                ExportAction::SAVE,
                None,
                &settings,
                false,
                None,
                || PathBuf::from("/tmp/auto/Screenshot.png"),
                || panic!("tempSave should not be called"),
            )
            .unwrap();
        assert_eq!(
            plan.save_path,
            Some(PathBuf::from("/tmp/auto/Screenshot.png"))
        );
        assert_eq!(plan.save_suffix.as_deref(), Some("png"));
        assert!(!plan.copy_image);
        assert!(plan.copy_path.is_none());
    }

    #[test]
    fn plan_share_encoded_data_when_formats_match() {
        let mut session = ExportSession::new();
        session.set_new_image(true);
        let mut settings = settings();
        settings.image_save.preferred_image_format = "jpeg".into();
        let plan = session
            .plan_image_export(
                ExportAction::SAVE | ExportAction::COPY_IMAGE,
                Some(Path::new("/tmp/a.jpg")),
                &settings,
                false,
                None,
                || unreachable!(),
                || unreachable!(),
            )
            .unwrap();
        assert_eq!(plan.save_suffix.as_deref(), Some("jpg"));
        assert!(plan.reuse_saved_bytes_for_clipboard);
        assert!(plan.copy_image);
        assert!(!plan.copy_path_uses_temp);

        let plan = session
            .plan_image_export(
                ExportAction::SAVE | ExportAction::COPY_IMAGE,
                Some(Path::new("/tmp/a.png")),
                &settings,
                false,
                None,
                || unreachable!(),
                || unreachable!(),
            )
            .unwrap();
        assert!(!plan.reuse_saved_bytes_for_clipboard);
    }

    #[test]
    fn plan_clipboard_dedupe_skips_copy_image() {
        let mut session = ExportSession::new();
        session.set_new_image(true);
        let settings = settings();
        let plan = session
            .plan_image_export(
                ExportAction::COPY_IMAGE,
                None,
                &settings,
                true,
                None,
                || unreachable!(),
                || unreachable!(),
            )
            .unwrap();
        assert!(!plan.copy_image);
    }

    #[test]
    fn plan_copy_path_uses_save_path_or_last_saved_or_temp() {
        let mut session = ExportSession::new();
        session.set_new_image(true);
        let mut settings = settings();
        settings.general.clipboard_group = ClipboardGroup::PostScreenshotCopyLocation;

        // Saved path takes precedence and implicit copy path applies.
        let plan = session
            .plan_image_export(
                ExportAction::SAVE,
                Some(Path::new("/tmp/a.png")),
                &settings,
                false,
                None,
                || unreachable!(),
                || unreachable!(),
            )
            .unwrap();
        assert_eq!(plan.copy_path, Some(PathBuf::from("/tmp/a.png")));
        assert!(!plan.copy_path_uses_temp);

        // Explicit CopyPath without save and image unsaved → temp path.
        let plan = session
            .plan_image_export(
                ExportAction::COPY_PATH,
                None,
                &settings,
                false,
                None,
                || unreachable!(),
                || PathBuf::from("/tmp/Spectacle.AAAAAA/Screenshot.png"),
            )
            .unwrap();
        assert_eq!(
            plan.copy_path,
            Some(PathBuf::from("/tmp/Spectacle.AAAAAA/Screenshot.png"))
        );
        assert!(plan.copy_path_uses_temp);

        // Previously saved image uses lastImageSaveLocation.
        session.mark_saved_not_in_temp();
        let plan = session
            .plan_image_export(
                ExportAction::COPY_PATH,
                None,
                &settings,
                false,
                Some(Path::new("/tmp/last.png")),
                || unreachable!(),
                || panic!("tempSave should not be called for saved image"),
            )
            .unwrap();
        assert_eq!(plan.copy_path, Some(PathBuf::from("/tmp/last.png")));
        assert!(!plan.copy_path_uses_temp);
    }
}
