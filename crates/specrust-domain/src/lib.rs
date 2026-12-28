//! Pure domain types for the Rust migration of KDE Spectacle.
//!
//! This crate has no Qt, no IO, no async runtime. It mirrors the enums, value
//! objects and naming rules that the C++ Spectacle 6.8.80 owns in `src/`.
#![forbid(unsafe_code)]

pub mod capture;
pub mod error;
pub mod export;
pub mod filename;
pub mod filename_engine;
pub mod geometry;
pub mod selection;

pub use capture::{CaptureMode, GrabMode, RecordingMode, RecordingState, ShutterMode, VideoFormat};
pub use error::DomainError;
pub use export::ExportAction;
pub use filename_engine::{DateTimeFormatter, EnglishDateTimeFormatter, format_filename};
pub use selection::{
    CursorShape, Key, Location, Modifiers, MouseButton, RememberSelectionRect, SelectionEngine,
    SelectionSettings, ShowMagnifierMode, to_aligned_rect,
};
