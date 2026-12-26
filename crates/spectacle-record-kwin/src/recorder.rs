//! Recorder abstraction and state mapping (`PipeWireBaseEncodedStream::State`).

use std::path::PathBuf;

use spectacle_record::Encoder;

use crate::error::RecordError;

/// `PipeWireBaseEncodedStream::State` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum RecorderState {
    Idle = 0,
    Recording = 1,
    Rendering = 2,
    Paused = 3,
}

impl RecorderState {
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Idle),
            1 => Some(Self::Recording),
            2 => Some(Self::Rendering),
            3 => Some(Self::Paused),
            _ => None,
        }
    }
}

/// Configuration applied when the PipeWire stream is created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecorderConfig {
    pub output_path: PathBuf,
    pub encoder: Encoder,
    pub system_audio: bool,
    pub microphone: bool,
    pub max_pending_frames: u32,
    pub node_id: Option<u32>,
    pub object_serial: Option<u64>,
}

/// Abstraction of KPipeWire/FFmpeg recorder used by the controller.
pub trait Recorder {
    fn state(&self) -> RecorderState;
    fn suggested_encoders(&self) -> Vec<Encoder>;
    fn configure(&mut self, config: &RecorderConfig) -> Result<(), RecordError>;
    fn start(&mut self) -> Result<(), RecordError>;
    fn stop(&mut self) -> Result<(), RecordError>;
    fn set_max_pending_frames(&mut self, frames: u32);
    /// Whether the active recorder pipeline has system audio or microphone.
    fn is_recording_audio(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorder_state_raw_values_match_kpipewire() {
        assert_eq!(RecorderState::from_raw(0), Some(RecorderState::Idle));
        assert_eq!(RecorderState::from_raw(1), Some(RecorderState::Recording));
        assert_eq!(RecorderState::from_raw(2), Some(RecorderState::Rendering));
        assert_eq!(RecorderState::from_raw(3), Some(RecorderState::Paused));
        assert_eq!(RecorderState::from_raw(4), None);
        assert_eq!(RecorderState::Idle as i32, 0);
        assert_eq!(RecorderState::Paused as i32, 3);
    }
}
