//! Pure command-line core for the Rust Spectacle migration (F7.1).
//!
//! Ports the 23 options of `CommandLineOptions.h` (snapshot 6.8.80), the
//! standard `KAboutData`/`QCommandLineParser` options, the deprecated
//! `-t/--transientonly` alias from 6.8.4 (ADR-0012), start-mode precedence,
//! per-mode defaults from `SpectacleCore::activate` and the platform override
//! environment variables (`SPECTACLE_IMAGE_PLATFORM` /
//! `SPECTACLE_VIDEO_PLATFORM`).
#![forbid(unsafe_code)]

pub mod help;
pub mod options;
pub mod parse;
pub mod platform;
pub mod resolve;

pub use help::{
    APP_VERSION, AboutData, BASE_VERSION, author_text, license_text, render_help, render_help_all,
    version_text,
};
pub use options::{Cli, OPTION_COUNT, OptionId};
pub use parse::{CliError, CliErrorKind, Invocation, ParsedAction, parse_argv};
pub use platform::{
    ImagePlatform, PlatformChoice, VideoPlatform, VideoPlatformChoice,
    WAYLAND_KWIN_REQUIRED_MESSAGE, WaylandKwinGuard, select_image_platform, select_video_platform,
    wayland_kwin_guard,
};
pub use resolve::{
    ActionKind, ActivationPlan, StartMode, export_actions, resolve, resolve_with_paths,
};
