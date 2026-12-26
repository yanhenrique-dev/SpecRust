//! Pure screen-recording core for the Rust migration (F5): recording state
//! machine and clock, recording modes, video formats/encoders, audio gating
//! and the PipeWire frame-budget formula.
//!
//! No Qt, no IO and no `unsafe`; the Qt/Wayland shell injects the recorder,
//! PipeWire streams and notifications through shims while all decisions live
//! here.
#![forbid(unsafe_code)]

pub mod budget;
pub mod formats;
pub mod modes;
pub mod state;
pub mod time;

pub use budget::{
    FRAME_BUDGET_DEFAULT_MAX_FRAMES, FRAME_BUDGET_MIN_FRAMES, FRAME_BUDGET_RECHECK_MS,
    FRAME_BYTES_PER_PIXEL, available_frames, frame_bytes,
};
pub use formats::{
    Encoder, RecordingAudio, VideoFormatItem, VideoFormats, audio_flags_for_format_bits,
    encoder_for_format, format_for_encoder, format_for_extension_bits, format_for_output,
    format_for_path_bits, format_from_bits, format_supports_audio_bits, formats_from_encoders,
    video_format_items, video_format_label,
};
pub use modes::{
    RecordingModeItem, RecordingModes, build_recording_items, recording_mode_for_bit,
    recording_mode_label,
};
pub use spectacle_domain::{RecordingMode, RecordingState, VideoFormat};
pub use state::{RECORDED_TIME_TICK_MS, RecordingSession};
pub use time::format_duration;
