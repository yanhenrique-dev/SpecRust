//! Port of `VideoPlatform::setRecordingState/timerEvent/setRecordingMode`.

use spectacle_domain::{RecordingMode, RecordingState};

/// Timer cadence used by `VideoPlatform` to refresh `recordedTime`
/// (`m_basicTimer.start(1000, ...)`).
pub const RECORDED_TIME_TICK_MS: i64 = 1_000;

/// Pure recording state machine and clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingSession {
    state: RecordingState,
    mode: Option<RecordingMode>,
    recorded_time_ms: i64,
    started_at_ms: Option<i64>,
}

impl Default for RecordingSession {
    fn default() -> Self {
        Self::new()
    }
}

impl RecordingSession {
    pub const fn new() -> Self {
        Self {
            state: RecordingState::NotRecording,
            mode: None,
            recorded_time_ms: 0,
            started_at_ms: None,
        }
    }

    pub const fn state(&self) -> RecordingState {
        self.state
    }

    /// `VideoPlatform::isRecording()`: true only in `Recording`.
    pub const fn is_recording(&self) -> bool {
        matches!(self.state, RecordingState::Recording)
    }

    pub const fn recording_mode(&self) -> Option<RecordingMode> {
        self.mode
    }

    pub const fn recorded_time_ms(&self) -> i64 {
        self.recorded_time_ms
    }

    /// Port of `VideoPlatform::setRecordingState`. Returns whether the state
    /// changed (the C++ returns early when the state is unchanged).
    pub fn set_state(&mut self, state: RecordingState, now_ms: i64) -> bool {
        if state == self.state {
            return false;
        }
        match state {
            RecordingState::NotRecording => {
                self.recorded_time_ms = 0;
                self.started_at_ms = None;
            }
            RecordingState::Recording => {
                self.recorded_time_ms = 0;
                self.started_at_ms = Some(now_ms);
            }
            RecordingState::Rendering | RecordingState::Finished => {
                if let Some(started_at) = self.started_at_ms {
                    self.recorded_time_ms = now_ms.saturating_sub(started_at).max(0);
                }
                self.started_at_ms = None;
            }
        }
        if state != RecordingState::Recording {
            self.mode = None;
        }
        self.state = state;
        true
    }

    /// Port of `setRecordingMode` when the stream is created/started.
    pub fn set_mode(&mut self, mode: RecordingMode) -> bool {
        if self.mode == Some(mode) {
            return false;
        }
        self.mode = Some(mode);
        true
    }

    /// Port of the 1-second `timerEvent`: refresh `recordedTime` while
    /// recording. Returns whether the recorded time changed.
    pub fn tick(&mut self, now_ms: i64) -> bool {
        if !self.is_recording() {
            return false;
        }
        let Some(started_at) = self.started_at_ms else {
            return false;
        };
        let elapsed = now_ms.saturating_sub(started_at).max(0);
        if elapsed == self.recorded_time_ms {
            return false;
        }
        self.recorded_time_ms = elapsed;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_is_not_recording() {
        let session = RecordingSession::new();
        assert_eq!(session.state(), RecordingState::NotRecording);
        assert!(!session.is_recording());
        assert_eq!(session.recorded_time_ms(), 0);
        assert_eq!(session.recording_mode(), None);
    }

    #[test]
    fn start_sets_recording_and_timer() {
        let mut session = RecordingSession::new();
        assert!(session.set_mode(RecordingMode::Region));
        assert!(session.set_state(RecordingState::Recording, 1_000));
        assert!(session.is_recording());
        assert_eq!(session.recording_mode(), Some(RecordingMode::Region));
        assert_eq!(session.recorded_time_ms(), 0);
    }

    #[test]
    fn tick_updates_recorded_time_only_while_recording() {
        let mut session = RecordingSession::new();
        session.set_mode(RecordingMode::Screen);
        session.set_state(RecordingState::Recording, 1_000);
        assert!(session.tick(2_000));
        assert_eq!(session.recorded_time_ms(), 1_000);
        assert!(session.tick(3_500));
        assert_eq!(session.recorded_time_ms(), 2_500);
        assert!(!session.tick(3_500));
        session.set_state(RecordingState::Rendering, 4_000);
        assert!(!session.tick(5_000));
        assert_eq!(session.recorded_time_ms(), 3_000);
    }

    #[test]
    fn rendering_freezes_elapsed_and_clears_mode() {
        let mut session = RecordingSession::new();
        session.set_mode(RecordingMode::Window);
        session.set_state(RecordingState::Recording, 10_000);
        assert!(session.set_state(RecordingState::Rendering, 14_500));
        assert_eq!(session.recorded_time_ms(), 4_500);
        assert_eq!(session.recording_mode(), None);
        assert!(!session.is_recording());
        assert!(!session.set_state(RecordingState::Rendering, 15_000));
        assert_eq!(session.recorded_time_ms(), 4_500);
    }

    #[test]
    fn rendering_then_finished_keeps_recorded_time() {
        let mut session = RecordingSession::new();
        session.set_mode(RecordingMode::Region);
        session.set_state(RecordingState::Recording, 1_000);
        session.set_state(RecordingState::Rendering, 6_000);
        assert!(session.set_state(RecordingState::Finished, 9_000));
        assert_eq!(session.recorded_time_ms(), 5_000);
        assert_eq!(session.state(), RecordingState::Finished);
    }

    #[test]
    fn direct_finished_while_recording_stops_clock() {
        let mut session = RecordingSession::new();
        session.set_mode(RecordingMode::Screen);
        session.set_state(RecordingState::Recording, 500);
        assert!(session.set_state(RecordingState::Finished, 3_000));
        assert_eq!(session.recorded_time_ms(), 2_500);
        assert!(!session.is_recording());
        assert_eq!(session.recording_mode(), None);
    }

    #[test]
    fn not_recording_resets_time_and_mode() {
        let mut session = RecordingSession::new();
        session.set_mode(RecordingMode::Region);
        session.set_state(RecordingState::Recording, 1_000);
        session.tick(4_000);
        assert!(session.set_state(RecordingState::NotRecording, 4_500));
        assert_eq!(session.recorded_time_ms(), 0);
        assert_eq!(session.recording_mode(), None);
        assert!(!session.tick(5_000));
    }

    #[test]
    fn same_state_is_noop() {
        let mut session = RecordingSession::new();
        assert!(!session.set_state(RecordingState::NotRecording, 100));
        session.set_state(RecordingState::Recording, 100);
        session.tick(1_100);
        assert!(!session.set_state(RecordingState::Recording, 2_000));
        assert_eq!(session.recorded_time_ms(), 1_000);
    }

    #[test]
    fn restarting_recording_resets_elapsed() {
        let mut session = RecordingSession::new();
        session.set_mode(RecordingMode::Screen);
        session.set_state(RecordingState::Recording, 1_000);
        session.set_state(RecordingState::Finished, 5_000);
        assert_eq!(session.recorded_time_ms(), 4_000);
        session.set_mode(RecordingMode::Window);
        assert!(session.set_state(RecordingState::Recording, 10_000));
        assert_eq!(session.recorded_time_ms(), 0);
        assert_eq!(session.recording_mode(), Some(RecordingMode::Window));
        assert!(session.tick(11_000));
        assert_eq!(session.recorded_time_ms(), 1_000);
    }

    #[test]
    fn negative_elapsed_clamps_to_zero() {
        let mut session = RecordingSession::new();
        session.set_state(RecordingState::Recording, 5_000);
        assert!(!session.tick(4_000));
        assert_eq!(session.recorded_time_ms(), 0);
        session.set_state(RecordingState::Rendering, 4_000);
        assert_eq!(session.recorded_time_ms(), 0);
    }

    #[test]
    fn set_mode_deduplicates() {
        let mut session = RecordingSession::new();
        assert!(session.set_mode(RecordingMode::Region));
        assert!(!session.set_mode(RecordingMode::Region));
        assert!(session.set_mode(RecordingMode::Screen));
        assert_eq!(session.recording_mode(), Some(RecordingMode::Screen));
    }
}
