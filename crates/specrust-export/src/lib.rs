//! Pure export core for the Rust migration (F4): format/quality rules,
//! filename auto-increment, temporary workspace, atomic local save,
//! `autoExportActions` and the state/planning of `ExportManager`.
//!
//! No Qt and no `unsafe`; the Qt shell injects encoders, clipboard, dialogs
//! and KIO through minimal shims while all decisions live here.
#![forbid(unsafe_code)]

pub mod actions;
pub mod error;
pub mod format;
pub mod local_save;
pub mod naming;
pub mod session;
pub mod temp_workspace;

pub use actions::{
    AutoExportSettings, CliExportOptions, StartMode, adjust_actions_for_ocr_export,
    auto_export_actions, should_copy_path, should_quit_after_export,
};
pub use error::{ExportError, ExportResult};
pub use format::{
    DEFAULT_IMAGE_QUALITY, ImageFormat, PNG_COMPRESSION, can_share_encoded_data,
    canonical_preferred_format, canonical_suffix, image_file_suffix, writer_compression,
    writer_quality,
};
pub use local_save::{
    clean_path, create_parent_directory, ensure_location_exists, write_local_file_atomic,
    write_temp_file,
};
pub use naming::{
    MAX_FILENAME_LEN, auto_increment_filename, autosave_filename, truncated_filename,
};
pub use session::{ExportSession, ImageExportPlan};
pub use temp_workspace::{TempWorkspace, cleanup_old_unlocked};
