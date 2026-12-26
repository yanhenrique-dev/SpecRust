//! Configuration for the Rust Spectacle migration.
//!
//! Reads and writes a KConfig-compatible `spectaclerc`, preserving unknown
//! groups/keys (including the KQuickImageEditor `[Annotations]` group and
//! `[ViewerWindow]` state) so the C++ and Rust versions can share the file.
#![forbid(unsafe_code)]

pub mod error;
pub mod kconfig;
pub mod migrations;
pub mod settings;

pub use error::ConfigError;
pub use kconfig::{
    KConfigFile, decode_list, decode_rect, decode_string, encode_list, encode_rect, encode_string,
};
pub use migrations::{
    KEEP_OLD_THRESHOLD_UNIX, MigrationContext, MigrationId, run_all as run_config_migrations,
};
pub use settings::{
    ClipboardGroup, DefaultLocations, GeneralSettings, GuiConfigSettings, ImageSaveSettings,
    LaunchAction, LocalizedDefaults, PrintKeyRunningAction, RectF, RememberSelectionRect, Settings,
    SettingsStore, ShowMagnifier, VideoSaveSettings,
};
pub use spectacle_domain::CaptureMode;
