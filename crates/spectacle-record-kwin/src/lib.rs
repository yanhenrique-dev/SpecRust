//! KWin/Wayland screen-recording backend for the Rust migration (F5).
//!
//! - `queryWindowInfo` via zbus (`org.kde.KWin` at `/KWin`);
//! - `zkde_screencast_unstable_v1` v3–v5 client via wayland-client
//!   (`stream_output`/`stream_window`/`stream_region`);
//! - output validation/directory creation and the recording controller with
//!   its serialized start queue and recorder state mapping.
//!
//! The PipeWire encoder is abstracted by the [`Recorder`] trait (the actual
//! KPipeWire/FFmpeg pipeline is injected by the Qt/Wayland shell), keeping this
//! crate free of unsafe code.
#![forbid(unsafe_code)]

pub mod controller;
pub mod error;
pub mod output;
pub mod recorder;
pub mod types;
pub mod wayland;
pub mod window_info;

pub use controller::{
    ActiveRecording, PendingStart, RecordEvent, RecordingController, ScreencastBackend,
    StreamEvent, StreamId, StreamRequest,
};
pub use error::RecordError;
pub use output::{ensure_output_directory, resolve_output_format};
pub use recorder::{Recorder, RecorderConfig, RecorderState};
pub use types::{
    CursorMode, RecordOptions, RecordRequest, Rect, ScreenInfo, WindowInfo, frame_bytes_for_region,
    round_region,
};
pub use wayland::WaylandScreencast;
pub use window_info::{
    KWinWindowInfoClient, Selection, WindowInfoError, WindowInfoProvider, query_selection,
    select_screen, select_window,
};
