//! Recording controller: start queue, stream lifecycle and recorder-state
//! mapping, ported from `VideoPlatformWayland.cpp`.

use std::collections::VecDeque;
use std::path::PathBuf;

use specrust_record::{
    Encoder, RecordingMode, RecordingModes, RecordingSession, RecordingState, VideoFormat,
    VideoFormats, audio_flags_for_format_bits, available_frames, encoder_for_format,
    format_supports_audio_bits, formats_from_encoders, frame_bytes,
};

use crate::error::RecordError;
use crate::output::{ensure_output_directory, resolve_output_format};
use crate::recorder::{Recorder, RecorderConfig, RecorderState};
use crate::types::{
    CursorMode, RecordRequest, Rect, ScreenInfo, frame_bytes_for_region, round_region,
};
use crate::window_info::{Selection, WindowInfoProvider, query_selection};

pub type StreamId = u32;

/// Wayland stream requests passed to a [`ScreencastBackend`].
#[derive(Debug, Clone, PartialEq)]
pub enum StreamRequest {
    Output {
        output_index: usize,
        cursor: CursorMode,
    },
    Window {
        uuid: String,
        cursor: CursorMode,
    },
    Region {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        scale: f64,
        cursor: CursorMode,
    },
}

/// Events emitted by the screencast backend (`ScreencastingStream` signals).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamEvent {
    Created {
        stream: StreamId,
        node_id: u32,
        object_serial: Option<u64>,
    },
    Failed {
        stream: StreamId,
        error: String,
    },
    Closed {
        stream: StreamId,
    },
}

/// Abstraction over the Wayland screencast protocol client.
pub trait ScreencastBackend {
    fn is_available(&self) -> bool;
    fn supports_region_autoscale(&self) -> bool {
        false
    }
    fn request_stream(&mut self, request: StreamRequest) -> Result<StreamId, RecordError>;
    fn close_stream(&mut self, stream: StreamId);
    fn poll_events(&mut self) -> Result<Vec<StreamEvent>, RecordError>;
}

/// UI-facing events corresponding to `VideoPlatform` signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordEvent {
    RegionRequested,
    /// REC-10: minimize visible windows intersecting the recording area (the
    /// shell closes fullscreen windows first and never minimizes SpecRust's
    /// own windows). REC-08: carries geometry/caption/desktopFile resolved
    /// from `queryWindowInfo` for window recordings.
    MinimizeWindows {
        rect: Rect,
        caption: Option<String>,
        desktop_file: Option<String>,
        is_specrust_target: bool,
    },
    RecordingCanceled(String),
    RecordingFailed(String),
    RecordingSaved(PathBuf),
    RecordingStateChanged(RecordingState),
    RecordedTimeChanged(i64),
}

#[derive(Debug, Clone)]
struct StartingRecording {
    request: RecordRequest,
    format: VideoFormat,
    frame_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingStart {
    pub request: RecordRequest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveRecording {
    pub mode: RecordingMode,
    pub output_path: PathBuf,
    pub format: VideoFormat,
    pub encoder: Encoder,
    pub frame_bytes: u64,
    pub node_id: u32,
    pub object_serial: Option<u64>,
}

/// Coordinates `queryWindowInfo`, Wayland stream creation, the start queue,
/// recorder configuration/state mapping and the 1 s clock.
pub struct RecordingController<S: ScreencastBackend, R: Recorder, P: WindowInfoProvider> {
    backend: S,
    recorder: R,
    window_info: P,
    session: RecordingSession,
    cursor_pos: (i32, i32),
    screens: Vec<ScreenInfo>,
    pending_starts: VecDeque<RecordRequest>,
    start_in_flight: bool,
    active_stream: Option<StreamId>,
    starting: Option<StartingRecording>,
    active: Option<ActiveRecording>,
    ignored_starts: u32,
}

impl<S: ScreencastBackend, R: Recorder, P: WindowInfoProvider> RecordingController<S, R, P> {
    pub fn new(backend: S, recorder: R, window_info: P) -> Self {
        Self {
            backend,
            recorder,
            window_info,
            session: RecordingSession::new(),
            cursor_pos: (0, 0),
            screens: Vec::new(),
            pending_starts: VecDeque::new(),
            start_in_flight: false,
            active_stream: None,
            starting: None,
            active: None,
            ignored_starts: 0,
        }
    }

    pub fn set_environment(&mut self, cursor_pos: (i32, i32), screens: Vec<ScreenInfo>) {
        self.cursor_pos = cursor_pos;
        self.screens = screens;
    }

    pub fn session(&self) -> &RecordingSession {
        &self.session
    }

    pub fn backend(&self) -> &S {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut S {
        &mut self.backend
    }

    pub fn recorder(&self) -> &R {
        &self.recorder
    }

    pub fn recorder_mut(&mut self) -> &mut R {
        &mut self.recorder
    }

    pub fn pending_starts(&self) -> &VecDeque<RecordRequest> {
        &self.pending_starts
    }

    pub fn active_stream(&self) -> Option<StreamId> {
        self.active_stream
    }

    pub fn active_recording(&self) -> Option<&ActiveRecording> {
        self.active.as_ref()
    }

    pub fn ignored_starts(&self) -> u32 {
        self.ignored_starts
    }

    /// `VideoPlatformWayland::supportedRecordingModes`.
    pub fn supported_modes(&self) -> RecordingModes {
        if self.backend.is_available() {
            RecordingModes::ALL
        } else {
            RecordingModes::NONE
        }
    }

    /// `VideoPlatformWayland::supportedFormats`.
    pub fn supported_formats(&self) -> VideoFormats {
        if !self.backend.is_available() {
            return VideoFormats::NONE;
        }
        formats_from_encoders(&self.recorder.suggested_encoders())
    }

    /// `VideoPlatform::isRecordingAudio()` equivalent from the active config.
    pub fn is_recording_audio(&self) -> bool {
        self.active.as_ref().is_some_and(|active| {
            let supported = format_supports_audio_bits(active.format as i32);
            supported && self.recorder.is_recording_audio()
        })
    }

    /// `startRecording`: immediate start unless a start is in flight, in which
    /// case it is queued (serialized by `m_recorderFuture.then` in C++).
    pub fn start_recording(&mut self, request: RecordRequest) -> Vec<RecordEvent> {
        if self.start_in_flight || !self.pending_starts.is_empty() {
            self.pending_starts.push_back(request);
            return Vec::new();
        }
        let events = self.process_start(request);
        self.drain_pending(events)
    }

    /// True while a start is waiting for the backend stream event (PipeWire
    /// node/serial) or while another start is queued behind it.
    pub fn is_starting(&self) -> bool {
        self.start_in_flight || !self.pending_starts.is_empty()
    }

    fn error_events(mode: RecordingMode, error: RecordError) -> Vec<RecordEvent> {
        match error {
            RecordError::Cancelled(_) => vec![RecordEvent::RecordingCanceled(error.to_string())],
            _ => {
                let _ = mode;
                vec![RecordEvent::RecordingFailed(error.to_string())]
            }
        }
    }

    fn process_start(&mut self, request: RecordRequest) -> Vec<RecordEvent> {
        if !matches!(
            self.session.state(),
            RecordingState::NotRecording | RecordingState::Finished
        ) || self.active_stream.is_some()
            || self.active.is_some()
        {
            self.ignored_starts += 1;
            return Vec::new();
        }
        if !self.backend.is_available() {
            return vec![RecordEvent::RecordingFailed(
                RecordError::backend_unavailable().to_string(),
            )];
        }
        let format = match resolve_output_format(request.preferred_format, &request.output_path) {
            Ok(format) => format,
            Err(error) => return vec![RecordEvent::RecordingFailed(error.to_string())],
        };
        if let Err(error) = ensure_output_directory(&request.output_path) {
            return vec![RecordEvent::RecordingFailed(error.to_string())];
        }

        let mode = request.mode;
        let cursor = CursorMode::from_include_pointer(request.include_pointer);
        let mut pre_events = Vec::new();
        let (stream_request, frame_bytes) = match mode {
            RecordingMode::Screen => {
                let screen = match request.options.screen.clone() {
                    Some(screen) => screen,
                    None => match query_selection(
                        &self.window_info,
                        RecordingMode::Screen,
                        self.cursor_pos,
                        &self.screens,
                    ) {
                        Ok(Selection::Screen(screen)) => screen,
                        Ok(Selection::Window(_)) => {
                            return vec![RecordEvent::RecordingFailed(
                                RecordError::SelectionNotSupported.to_string(),
                            )];
                        }
                        Err(error) => return Self::error_events(mode, error),
                    },
                };
                pre_events.push(RecordEvent::MinimizeWindows {
                    rect: screen.geometry(),
                    caption: None,
                    desktop_file: None,
                    is_specrust_target: false,
                });
                let (w, h) = screen.scaled_size();
                (
                    StreamRequest::Output {
                        output_index: screen.output_index,
                        cursor,
                    },
                    frame_bytes(w, h),
                )
            }
            RecordingMode::Window => {
                let window = match request.options.window.clone() {
                    Some(window) if !window.uuid_value().is_empty() => window,
                    _ => match query_selection(
                        &self.window_info,
                        RecordingMode::Window,
                        self.cursor_pos,
                        &self.screens,
                    ) {
                        Ok(Selection::Window(window)) => window,
                        Ok(Selection::Screen(_)) => {
                            return vec![RecordEvent::RecordingFailed(
                                RecordError::SelectionNotSupported.to_string(),
                            )];
                        }
                        Err(error) => return Self::error_events(mode, error),
                    },
                };
                let dpr = self
                    .screens
                    .iter()
                    .find(|screen| screen.contains(window.center().0, window.center().1))
                    .map(|screen| screen.device_pixel_ratio)
                    .unwrap_or(1.0);
                let bytes = frame_bytes_for_region(window.geometry(), dpr);
                let is_specrust_target = match (
                    request.own_desktop_file.as_deref(),
                    window.desktop_file.as_deref(),
                ) {
                    (Some(own), Some(target)) if !own.is_empty() => {
                        let own = own.strip_suffix(".desktop").unwrap_or(own);
                        let target = target.strip_suffix(".desktop").unwrap_or(target);
                        own == target
                    }
                    _ => false,
                };
                pre_events.push(RecordEvent::MinimizeWindows {
                    rect: window.geometry(),
                    caption: window.caption.clone(),
                    desktop_file: window.desktop_file.clone(),
                    is_specrust_target,
                });
                (
                    StreamRequest::Window {
                        uuid: window.uuid_value().to_string(),
                        cursor,
                    },
                    bytes,
                )
            }
            RecordingMode::Region => {
                let Some(rect) = request.options.region else {
                    return vec![RecordEvent::RegionRequested];
                };
                if rect.is_empty() {
                    return vec![RecordEvent::RegionRequested];
                }
                let rounded = round_region(rect);
                let mut scaling = 1.0f64;
                for screen in &self.screens {
                    if rect.intersects(&screen.geometry_f()) {
                        scaling = scaling.max(screen.device_pixel_ratio);
                    }
                }
                let bytes = frame_bytes_for_region(rounded, scaling);
                let stream_scale = if self.backend.supports_region_autoscale() {
                    0.0
                } else {
                    scaling
                };
                (
                    StreamRequest::Region {
                        x: rounded.x,
                        y: rounded.y,
                        width: rounded.width as u32,
                        height: rounded.height as u32,
                        scale: stream_scale,
                        cursor,
                    },
                    bytes,
                )
            }
        };

        match self.backend.request_stream(stream_request) {
            Ok(stream) => {
                self.active_stream = Some(stream);
                self.start_in_flight = true;
                self.starting = Some(StartingRecording {
                    request,
                    format,
                    frame_bytes,
                });
                pre_events
            }
            Err(error) => {
                pre_events.push(RecordEvent::RecordingFailed(error.to_string()));
                pre_events
            }
        }
    }

    fn drain_pending(&mut self, mut events: Vec<RecordEvent>) -> Vec<RecordEvent> {
        if self.start_in_flight {
            return events;
        }
        while let Some(next) = self.pending_starts.pop_front() {
            let mut next_events = self.process_start(next);
            events.append(&mut next_events);
            if self.start_in_flight {
                break;
            }
        }
        events
    }

    fn set_session_state(&mut self, state: RecordingState, now_ms: i64) -> Vec<RecordEvent> {
        if !self.session.set_state(state, now_ms) {
            return Vec::new();
        }
        vec![
            RecordEvent::RecordingStateChanged(state),
            RecordEvent::RecordedTimeChanged(self.session.recorded_time_ms()),
        ]
    }

    /// `recordingStateChanged` handling from the C++ recorder state callback.
    pub fn on_recorder_state(&mut self, state: RecorderState, now_ms: i64) -> Vec<RecordEvent> {
        match state {
            RecorderState::Recording => {
                if self.session.state() != RecordingState::Recording {
                    if let Some(active) = &self.active {
                        self.session.set_mode(active.mode);
                    }
                    self.set_session_state(RecordingState::Recording, now_ms)
                } else {
                    Vec::new()
                }
            }
            RecorderState::Rendering => {
                if self.session.state() != RecordingState::Rendering {
                    self.set_session_state(RecordingState::Rendering, now_ms)
                } else {
                    Vec::new()
                }
            }
            RecorderState::Idle => {
                if self.session.state() == RecordingState::NotRecording
                    || self.session.state() == RecordingState::Finished
                {
                    return Vec::new();
                }
                let mut events = self.set_session_state(RecordingState::Finished, now_ms);
                if let Some(active) = self.active.take() {
                    if let Some(stream) = self.active_stream.take() {
                        self.backend.close_stream(stream);
                    }
                    self.start_in_flight = false;
                    events.push(RecordEvent::RecordingSaved(active.output_path));
                }
                events
            }
            RecorderState::Paused => Vec::new(),
        }
    }

    /// `finishRecording()`: asks the recorder to stop; Rendering/Finished come
    /// from the recorder state callbacks.
    pub fn finish_recording(&mut self) -> Result<(), RecordError> {
        self.recorder.stop()
    }

    /// Re-evaluated every 5 s by the memory timer in C++.
    pub fn recheck_frame_budget(&mut self, available_memory_bytes: Option<u64>) -> Option<u32> {
        let active = self.active.as_ref()?;
        let frames = available_frames(active.frame_bytes, available_memory_bytes);
        self.recorder.set_max_pending_frames(frames);
        Some(frames)
    }

    pub fn tick(&mut self, now_ms: i64) -> Vec<RecordEvent> {
        if self.session.tick(now_ms) {
            vec![RecordEvent::RecordedTimeChanged(
                self.session.recorded_time_ms(),
            )]
        } else {
            Vec::new()
        }
    }

    pub fn on_stream_event(&mut self, event: StreamEvent, now_ms: i64) -> Vec<RecordEvent> {
        let events = match event {
            StreamEvent::Created {
                stream,
                node_id,
                object_serial,
            } => {
                if self.active_stream != Some(stream) {
                    return Vec::new();
                }
                let Some(starting) = self.starting.take() else {
                    return Vec::new();
                };
                let suggested = self.recorder.suggested_encoders();
                let encoder = encoder_for_format(Some(starting.format), &suggested);
                if encoder == Encoder::NoEncoder {
                    self.backend.close_stream(stream);
                    self.active_stream = None;
                    self.start_in_flight = false;
                    let events = vec![RecordEvent::RecordingFailed(
                        RecordError::EncoderUnavailable(starting.format).to_string(),
                    )];
                    return self.drain_pending(events);
                }
                let audio = audio_flags_for_format_bits(
                    starting.format as i32,
                    starting.request.record_system_audio,
                    starting.request.record_microphone,
                );
                let max_pending = available_frames(
                    starting.frame_bytes,
                    starting.request.available_memory_bytes,
                );
                let config = RecorderConfig {
                    output_path: starting.request.output_path.clone(),
                    encoder,
                    system_audio: audio.system_audio,
                    microphone: audio.microphone,
                    max_pending_frames: max_pending,
                    node_id: Some(node_id),
                    object_serial,
                };
                let active = ActiveRecording {
                    mode: starting.request.mode,
                    output_path: starting.request.output_path.clone(),
                    format: starting.format,
                    encoder,
                    frame_bytes: starting.frame_bytes,
                    node_id,
                    object_serial,
                };
                if let Err(error) = self.recorder.configure(&config) {
                    self.backend.close_stream(stream);
                    self.active_stream = None;
                    self.start_in_flight = false;
                    return self
                        .drain_pending(vec![RecordEvent::RecordingFailed(error.to_string())]);
                }
                self.active = Some(active);
                if let Err(error) = self.recorder.start() {
                    self.active = None;
                    self.active_stream = None;
                    self.start_in_flight = false;
                    return self
                        .drain_pending(vec![RecordEvent::RecordingFailed(error.to_string())]);
                }
                self.start_in_flight = false;
                let state = self.recorder.state();
                let mut events = self.on_recorder_state(state, now_ms);
                let mut drained = self.drain_pending(Vec::new());
                events.append(&mut drained);
                events
            }
            StreamEvent::Failed { stream, error } => {
                if self.active_stream != Some(stream) {
                    return Vec::new();
                }
                self.backend.close_stream(stream);
                self.active_stream = None;
                self.starting = None;
                self.active = None;
                self.start_in_flight = false;
                let mut events = self.set_session_state(RecordingState::NotRecording, now_ms);
                events.push(RecordEvent::RecordingFailed(error));
                events
            }
            StreamEvent::Closed { stream } => {
                if self.active_stream != Some(stream) {
                    return Vec::new();
                }
                let mode = self
                    .active
                    .as_ref()
                    .map(|active| active.mode)
                    .or_else(|| self.starting.as_ref().map(|s| s.request.mode))
                    .unwrap_or(RecordingMode::Region);
                let _ = self.recorder.stop();
                self.active_stream = None;
                self.starting = None;
                self.active = None;
                self.start_in_flight = false;
                let mut events = self.set_session_state(RecordingState::Finished, now_ms);
                events.push(RecordEvent::RecordingFailed(
                    RecordError::StreamClosed(mode).to_string(),
                ));
                events
            }
        };
        self.drain_pending(events)
    }

    pub fn poll_backend_events(&mut self, now_ms: i64) -> Vec<RecordEvent> {
        let backend_events = match self.backend.poll_events() {
            Ok(events) => events,
            Err(error) => {
                if self.active_stream.is_none() && !self.start_in_flight {
                    return Vec::new();
                }
                let stream = self.active_stream.take();
                if let Some(stream) = stream {
                    self.backend.close_stream(stream);
                }
                self.starting = None;
                self.active = None;
                self.start_in_flight = false;
                let mut events = self.set_session_state(RecordingState::NotRecording, now_ms);
                events.push(RecordEvent::RecordingFailed(error.to_string()));
                return self.drain_pending(events);
            }
        };
        let mut events = Vec::new();
        for event in backend_events {
            events.append(&mut self.on_stream_event(event, now_ms));
        }
        events
    }

    pub fn poll_recorder_state(&mut self, now_ms: i64) -> Vec<RecordEvent> {
        let state = self.recorder.state();
        self.on_recorder_state(state, now_ms)
    }
}

// Re-export used by tests/consumers that build configs with the same encoders.
pub use specrust_record::Encoder as RecordEncoder;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::Recorder;
    use crate::types::WindowInfo;
    use crate::window_info::{WindowInfoError, WindowInfoProvider};
    use specrust_domain::geometry::RectF;
    use specrust_record::{RecordingMode, RecordingState};

    #[derive(Default)]
    struct FakeBackend {
        available: bool,
        autoscale: bool,
        requests: Vec<StreamRequest>,
        closed: Vec<StreamId>,
        events: VecDeque<StreamEvent>,
        next_id: StreamId,
        poll_error: Option<RecordError>,
    }

    impl FakeBackend {
        fn available() -> Self {
            Self {
                available: true,
                next_id: 1,
                ..Self::default()
            }
        }
    }

    impl ScreencastBackend for FakeBackend {
        fn is_available(&self) -> bool {
            self.available
        }
        fn supports_region_autoscale(&self) -> bool {
            self.autoscale
        }
        fn request_stream(&mut self, request: StreamRequest) -> Result<StreamId, RecordError> {
            self.requests.push(request);
            let id = self.next_id;
            self.next_id += 1;
            Ok(id)
        }
        fn close_stream(&mut self, stream: StreamId) {
            self.closed.push(stream);
        }
        fn poll_events(&mut self) -> Result<Vec<StreamEvent>, RecordError> {
            if let Some(error) = self.poll_error.take() {
                return Err(error);
            }
            Ok(self.events.drain(..).collect())
        }
    }

    struct FakeRecorder {
        state: RecorderState,
        suggested: Vec<Encoder>,
        configs: Vec<RecorderConfig>,
        max_pending_history: Vec<u32>,
        start_calls: u32,
        stop_calls: u32,
        start_state: RecorderState,
        stop_state: RecorderState,
        configure_error: Option<RecordError>,
        start_error: Option<RecordError>,
        audio_active: bool,
    }

    impl Default for FakeRecorder {
        fn default() -> Self {
            Self {
                state: RecorderState::Idle,
                suggested: vec![Encoder::Vp9, Encoder::H264Main, Encoder::Webp, Encoder::Gif],
                configs: Vec::new(),
                max_pending_history: Vec::new(),
                start_calls: 0,
                stop_calls: 0,
                start_state: RecorderState::Recording,
                stop_state: RecorderState::Rendering,
                configure_error: None,
                start_error: None,
                audio_active: false,
            }
        }
    }

    impl Recorder for FakeRecorder {
        fn state(&self) -> RecorderState {
            self.state
        }
        fn suggested_encoders(&self) -> Vec<Encoder> {
            self.suggested.clone()
        }
        fn configure(&mut self, config: &RecorderConfig) -> Result<(), RecordError> {
            if let Some(error) = self.configure_error.clone() {
                return Err(error);
            }
            self.configs.push(config.clone());
            self.max_pending_history.push(config.max_pending_frames);
            self.audio_active = config.system_audio || config.microphone;
            Ok(())
        }
        fn start(&mut self) -> Result<(), RecordError> {
            self.start_calls += 1;
            if let Some(error) = self.start_error.clone() {
                return Err(error);
            }
            self.state = self.start_state;
            Ok(())
        }
        fn stop(&mut self) -> Result<(), RecordError> {
            self.stop_calls += 1;
            self.state = self.stop_state;
            self.audio_active = false;
            Ok(())
        }
        fn set_max_pending_frames(&mut self, frames: u32) {
            self.max_pending_history.push(frames);
        }
        fn is_recording_audio(&self) -> bool {
            self.audio_active
        }
    }

    struct FakeProvider(Result<WindowInfo, WindowInfoError>);

    impl WindowInfoProvider for FakeProvider {
        fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
            self.0.clone()
        }
    }

    fn screens() -> Vec<ScreenInfo> {
        vec![
            ScreenInfo {
                name: "HDMI-A-1".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                device_pixel_ratio: 1.0,
                output_index: 0,
            },
            ScreenInfo {
                name: "DP-1".into(),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
                device_pixel_ratio: 2.0,
                output_index: 1,
            },
        ]
    }

    fn window(uuid: &str) -> WindowInfo {
        WindowInfo {
            uuid: Some(uuid.into()),
            x: 2000,
            y: 100,
            width: 400,
            height: 300,
            caption: Some("Janela".into()),
            desktop_file: Some("org.kde.dolphin".into()),
        }
    }

    fn controller(
        backend: FakeBackend,
        recorder: FakeRecorder,
        provider: Result<WindowInfo, WindowInfoError>,
    ) -> RecordingController<FakeBackend, FakeRecorder, FakeProvider> {
        let mut c = RecordingController::new(backend, recorder, FakeProvider(provider));
        c.set_environment((2000, 500), screens());
        c
    }

    fn output(name: &str) -> PathBuf {
        let dir = tempfile::tempdir().unwrap().keep();
        dir.join(name)
    }

    fn request(mode: RecordingMode, path: PathBuf) -> RecordRequest {
        RecordRequest::new(mode, path, VideoFormat::WebmVp9)
    }

    fn created_event(
        controller: &RecordingController<FakeBackend, FakeRecorder, FakeProvider>,
    ) -> StreamEvent {
        StreamEvent::Created {
            stream: controller.active_stream().unwrap(),
            node_id: 77,
            object_serial: Some(1234),
        }
    }

    #[test]
    fn supported_modes_and_formats_follow_backend_and_encoders() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        assert_eq!(c.supported_modes(), RecordingModes::ALL);
        assert_eq!(c.supported_formats().bits(), 15);

        c.recorder_mut().suggested = vec![Encoder::H264Baseline, Encoder::Gif];
        assert_eq!(c.supported_formats().bits(), 2 | 8);

        let unavailable = controller(
            FakeBackend::default(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        assert_eq!(unavailable.supported_modes(), RecordingModes::NONE);
        assert_eq!(unavailable.supported_formats(), VideoFormats::NONE);
    }

    #[test]
    fn region_without_rect_emits_region_requested() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let events = c.start_recording(request(RecordingMode::Region, output("r.webm")));
        assert_eq!(events, vec![RecordEvent::RegionRequested]);
        assert!(c.backend().requests.is_empty());
        assert_eq!(c.session().state(), RecordingState::NotRecording);
    }

    #[test]
    fn region_autoscale_uses_zero_scale_and_rounded_geometry() {
        let mut backend = FakeBackend::available();
        backend.autoscale = true;
        let mut c = controller(
            backend,
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Region, output("region.webm"));
        req.options.region = Some(RectF::new(10.2, 20.7, 100.0, 50.0));
        req.include_pointer = true;
        req.available_memory_bytes = Some(40_000_000);
        let events = c.start_recording(req);
        assert!(events.is_empty());
        assert_eq!(
            c.backend().requests[0],
            StreamRequest::Region {
                x: 11,
                y: 21,
                width: 99,
                height: 49,
                scale: 0.0,
                cursor: CursorMode::Embedded,
            }
        );
        let created = c.on_stream_event(created_event(&c), 1_000);
        assert!(created.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Recording
        )));
        let active = c.active_recording().unwrap();
        assert_eq!(active.mode, RecordingMode::Region);
        assert_eq!(active.encoder, Encoder::Vp9);
        assert_eq!(active.node_id, 77);
        assert_eq!(active.object_serial, Some(1234));
        // 99*49*4=19404; 0.75*40_000_000/19404=1546
        assert_eq!(c.recorder().configs[0].max_pending_frames, 1546);
        assert_eq!(c.recorder().configs[0].node_id, Some(77));
        assert_eq!(c.recorder().configs[0].object_serial, Some(1234));
    }

    #[test]
    fn region_without_autoscale_sends_max_dpr() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Region, output("region.webm"));
        req.options.region = Some(RectF::new(1900.0, 100.0, 100.0, 100.0));
        c.start_recording(req);
        // Intersects both screens (0..1920 and 1920..4480), max DPR = 2.0.
        assert_eq!(
            c.backend().requests[0],
            StreamRequest::Region {
                x: 1900,
                y: 100,
                width: 100,
                height: 100,
                scale: 2.0,
                cursor: CursorMode::Hidden,
            }
        );
    }

    #[test]
    fn screen_with_options_uses_output_stream() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("screen.webm"));
        req.options.screen = Some(screens()[1].clone());
        c.start_recording(req);
        assert_eq!(
            c.backend().requests[0],
            StreamRequest::Output {
                output_index: 1,
                cursor: CursorMode::Hidden
            }
        );
        c.on_stream_event(created_event(&c), 1_000);
        assert_eq!(c.recorder().configs[0].max_pending_frames, 50);
    }

    #[test]
    fn is_starting_tracks_stream_start_until_created_event() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Ok(window("{w}")),
        );
        assert!(!c.is_starting());
        let mut req = request(RecordingMode::Screen, output("screen.webm"));
        req.options.screen = Some(screens()[0].clone());
        let events = c.start_recording(req);
        assert!(matches!(
            events.as_slice(),
            [RecordEvent::MinimizeWindows { .. }]
        ));
        assert!(c.is_starting());
        let created = created_event(&c);
        c.backend_mut().events.push_back(created);
        let events = c.poll_backend_events(1_000);
        assert!(!c.is_starting());
        assert!(events.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Recording
        )));
    }

    #[test]
    fn screen_without_options_queries_kwin_and_selects_cursor_screen() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Ok(window("{w}")),
        );
        c.set_environment((0, 0), screens()); // cursor null -> center of window (2200,250) = DP-1
        let events = c.start_recording(request(RecordingMode::Screen, output("screen.webm")));
        assert!(matches!(
            events.as_slice(),
            [RecordEvent::MinimizeWindows { .. }]
        ));
        assert_eq!(
            c.backend().requests[0],
            StreamRequest::Output {
                output_index: 1,
                cursor: CursorMode::Hidden
            }
        );
    }

    #[test]
    fn window_without_options_queries_kwin_and_uses_uuid() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Ok(window("{abc}")),
        );
        let mut req = request(RecordingMode::Window, output("window.mp4"));
        req.preferred_format = VideoFormat::Mp4H264;
        req.include_pointer = true;
        c.start_recording(req);
        assert_eq!(
            c.backend().requests[0],
            StreamRequest::Window {
                uuid: "{abc}".into(),
                cursor: CursorMode::Embedded
            }
        );
        c.on_stream_event(created_event(&c), 1_000);
        let active = c.active_recording().unwrap();
        assert_eq!(active.format, VideoFormat::Mp4H264);
        assert_eq!(active.encoder, Encoder::H264Main);
    }

    #[test]
    fn screen_recording_emits_minimize_event_for_selected_screen() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("screen.webm"));
        req.options.screen = Some(screens()[1].clone());
        let events = c.start_recording(req);
        assert_eq!(
            events,
            vec![RecordEvent::MinimizeWindows {
                rect: Rect::new(1920, 0, 2560, 1440),
                caption: None,
                desktop_file: None,
                is_specrust_target: false,
            }]
        );
    }

    #[test]
    fn window_recording_forwards_geometry_caption_desktop_and_skips_own() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Ok(window("{abc}")),
        );
        let mut req = request(RecordingMode::Window, output("window.webm"));
        req.own_desktop_file = Some("org.specrust.SpecRust".into());
        let events = c.start_recording(req);
        assert_eq!(
            events,
            vec![RecordEvent::MinimizeWindows {
                rect: Rect::new(2000, 100, 400, 300),
                caption: Some("Janela".into()),
                desktop_file: Some("org.kde.dolphin".into()),
                is_specrust_target: false,
            }]
        );
        assert_eq!(
            c.backend().requests[0],
            StreamRequest::Window {
                uuid: "{abc}".into(),
                cursor: CursorMode::Hidden,
            }
        );

        let mut own = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Ok(WindowInfo {
                desktop_file: Some("org.specrust.SpecRust.desktop".into()),
                ..window("{self}")
            }),
        );
        let mut req = request(RecordingMode::Window, output("own.webm"));
        req.own_desktop_file = Some("org.specrust.SpecRust".into());
        assert_eq!(
            own.start_recording(req),
            vec![RecordEvent::MinimizeWindows {
                rect: Rect::new(2000, 100, 400, 300),
                caption: Some("Janela".into()),
                desktop_file: Some("org.specrust.SpecRust.desktop".into()),
                is_specrust_target: true,
            }]
        );
    }

    #[test]
    fn window_cancel_and_no_window_map_to_events() {
        let mut cancelled = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        assert_eq!(
            cancelled.start_recording(request(RecordingMode::Window, output("w.webm"))),
            vec![RecordEvent::RecordingCanceled(
                "Window recording canceled".into()
            )]
        );

        let mut missing = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Ok(WindowInfo {
                uuid: Some(String::new()),
                ..Default::default()
            }),
        );
        assert_eq!(
            missing.start_recording(request(RecordingMode::Window, output("w.webm"))),
            vec![RecordEvent::RecordingFailed(
                "Failed to select window: No window found".into()
            )]
        );
    }

    #[test]
    fn backend_unavailable_fails_before_any_stream() {
        let mut c = controller(
            FakeBackend::default(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        assert_eq!(
            c.start_recording(request(RecordingMode::Screen, output("s.webm"))),
            vec![RecordEvent::RecordingFailed(
                "KWin Screencasting is not available.".into()
            )]
        );
        assert!(c.backend().requests.is_empty());
    }

    #[test]
    fn unsupported_output_format_fails_before_stream() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let events = c.start_recording(request(RecordingMode::Screen, output("s.mkv")));
        assert!(
            matches!(events[0], RecordEvent::RecordingFailed(ref m) if m.contains("Unsupported video format"))
        );
        assert!(c.backend().requests.is_empty());
    }

    #[test]
    fn recorder_state_mapping_runs_rendering_finished_and_saved() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("rec.webm"));
        req.options.screen = Some(screens()[0].clone());
        c.start_recording(req);
        let created = c.on_stream_event(created_event(&c), 1_000);
        assert!(created.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Recording
        )));
        assert!(created.contains(&RecordEvent::RecordedTimeChanged(0)));

        let ticked = c.tick(3_500);
        assert_eq!(ticked, vec![RecordEvent::RecordedTimeChanged(2_500)]);

        c.finish_recording().unwrap();
        assert_eq!(c.recorder().stop_calls, 1);
        let rendering = c.poll_recorder_state(4_000);
        assert!(rendering.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Rendering
        )));
        assert!(rendering.contains(&RecordEvent::RecordedTimeChanged(3_000)));
        assert_eq!(c.session().state(), RecordingState::Rendering);

        c.recorder_mut().state = RecorderState::Idle;
        let finished = c.poll_recorder_state(4_200);
        assert!(finished.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Finished
        )));
        assert!(finished.contains(&RecordEvent::RecordingSaved(
            c.recorder().configs[0].output_path.clone()
        )));
        assert_eq!(c.session().state(), RecordingState::Finished);
        assert_eq!(c.session().recorded_time_ms(), 3_000);
        assert!(c.active_recording().is_none());
        assert!(
            finished
                .iter()
                .all(|e| !matches!(e, RecordEvent::RecordingFailed(_)))
        );
    }

    #[test]
    fn audio_is_gated_by_format_support() {
        for (format, expected) in [
            (VideoFormat::WebmVp9, (true, true)),
            (VideoFormat::Mp4H264, (true, true)),
            (VideoFormat::WebP, (false, false)),
            (VideoFormat::Gif, (false, false)),
        ] {
            let mut c = controller(
                FakeBackend::available(),
                FakeRecorder::default(),
                Err(WindowInfoError::Cancelled),
            );
            let mut req = request(
                RecordingMode::Screen,
                output(&format!("a.{}", format.extension())),
            );
            req.options.screen = Some(screens()[0].clone());
            req.preferred_format = format;
            req.record_system_audio = true;
            req.record_microphone = true;
            c.start_recording(req);
            c.on_stream_event(created_event(&c), 1_000);
            let config = &c.recorder().configs[0];
            assert_eq!((config.system_audio, config.microphone), expected);
            assert_eq!(c.is_recording_audio(), expected.0 || expected.1);
        }
    }

    #[test]
    fn queued_start_while_stream_in_flight_is_serialized() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut first = request(RecordingMode::Screen, output("first.webm"));
        first.options.screen = Some(screens()[0].clone());
        let mut second = request(RecordingMode::Screen, output("second.webm"));
        second.options.screen = Some(screens()[1].clone());
        let first_events = c.start_recording(first);
        assert!(matches!(
            first_events.as_slice(),
            [RecordEvent::MinimizeWindows { .. }]
        ));
        assert_eq!(c.backend().requests.len(), 1);
        let second_events = c.start_recording(second);
        assert!(second_events.is_empty());
        assert_eq!(c.pending_starts().len(), 1);
        assert_eq!(c.backend().requests.len(), 1);

        // If the first stream fails, the queued start runs next.
        let stream1 = c.active_stream().unwrap();
        let events = c.on_stream_event(
            StreamEvent::Failed {
                stream: stream1,
                error: "boom".into(),
            },
            1_000,
        );
        assert!(events.contains(&RecordEvent::RecordingFailed("boom".into())));
        assert_eq!(c.backend().requests.len(), 2);
        assert_eq!(c.active_stream(), Some(2));
        assert_eq!(c.session().state(), RecordingState::NotRecording);

        // The second succeeds -> Recording; a third start is ignored.
        c.on_stream_event(
            StreamEvent::Created {
                stream: 2,
                node_id: 88,
                object_serial: None,
            },
            1_100,
        );
        assert_eq!(c.session().state(), RecordingState::Recording);
        let mut third = request(RecordingMode::Screen, output("third.webm"));
        third.options.screen = Some(screens()[0].clone());
        let before_requests = c.backend().requests.len();
        assert!(c.start_recording(third).is_empty());
        assert_eq!(c.backend().requests.len(), before_requests);
        assert_eq!(c.ignored_starts(), 1);
    }

    #[test]
    fn queued_start_is_ignored_after_first_stream_starts_recording() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut first = request(RecordingMode::Screen, output("first.webm"));
        first.options.screen = Some(screens()[0].clone());
        c.start_recording(first);
        let mut second = request(RecordingMode::Screen, output("second.webm"));
        second.options.screen = Some(screens()[1].clone());
        c.start_recording(second);
        let events = c.on_stream_event(created_event(&c), 1_000);
        assert!(events.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Recording
        )));
        assert_eq!(c.backend().requests.len(), 1);
        assert!(c.pending_starts().is_empty());
        assert_eq!(c.ignored_starts(), 1);
    }

    #[test]
    fn stream_closed_emits_mode_specific_failure_and_finishes() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Window, output("w.webm"));
        req.options.window = Some(window("{w}"));
        c.start_recording(req);
        c.on_stream_event(created_event(&c), 1_000);
        let events = c.on_stream_event(
            StreamEvent::Closed {
                stream: c.active_stream().unwrap(),
            },
            2_000,
        );
        assert!(events.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Finished
        )));
        assert!(events.contains(&RecordEvent::RecordingFailed(
            "The stream closed because the target window changed in a way that disrupted the recording.".into()
        )));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, RecordEvent::RecordingSaved(_)))
        );
        assert_eq!(c.recorder().stop_calls, 1);
    }

    #[test]
    fn stream_failed_resets_state_and_emits_failure() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("s.webm"));
        req.options.screen = Some(screens()[0].clone());
        c.start_recording(req);
        c.on_stream_event(created_event(&c), 1_000);
        let events = c.on_stream_event(
            StreamEvent::Failed {
                stream: c.active_stream().unwrap(),
                error: "pipewire failed".into(),
            },
            2_000,
        );
        assert_eq!(c.session().state(), RecordingState::NotRecording);
        assert!(events.contains(&RecordEvent::RecordingFailed("pipewire failed".into())));
        assert!(c.active_recording().is_none());
    }

    #[test]
    fn recorder_errors_abort_start_and_close_stream() {
        let recorder = FakeRecorder {
            configure_error: Some(RecordError::Recorder("configure failed".into())),
            ..FakeRecorder::default()
        };
        let mut c = controller(
            FakeBackend::available(),
            recorder,
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("s.webm"));
        req.options.screen = Some(screens()[0].clone());
        c.start_recording(req);
        let events = c.on_stream_event(created_event(&c), 1_000);
        assert!(events.contains(&RecordEvent::RecordingFailed("configure failed".into())));
        assert_eq!(c.session().state(), RecordingState::NotRecording);
        assert_eq!(c.backend().closed, vec![1]);

        let recorder = FakeRecorder {
            start_error: Some(RecordError::Recorder("start failed".into())),
            ..FakeRecorder::default()
        };
        let mut c = controller(
            FakeBackend::available(),
            recorder,
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("s.webm"));
        req.options.screen = Some(screens()[0].clone());
        c.start_recording(req);
        let events = c.on_stream_event(created_event(&c), 1_000);
        assert!(events.contains(&RecordEvent::RecordingFailed("start failed".into())));
        assert!(c.active_recording().is_none());
    }

    #[test]
    fn missing_encoder_fails_on_created() {
        let recorder = FakeRecorder {
            suggested: vec![Encoder::Gif],
            ..FakeRecorder::default()
        };
        let mut c = controller(
            FakeBackend::available(),
            recorder,
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("s.webm"));
        req.options.screen = Some(screens()[0].clone());
        c.start_recording(req);
        let events = c.on_stream_event(created_event(&c), 1_000);
        assert_eq!(
            events,
            vec![RecordEvent::RecordingFailed(
                "Failed to record: No encoder available for webm".into()
            )]
        );
    }

    #[test]
    fn recheck_frame_budget_updates_recorder_max_pending() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Screen, output("s.webm"));
        req.options.screen = Some(screens()[0].clone());
        req.available_memory_bytes = None; // default 50
        c.start_recording(req);
        c.on_stream_event(created_event(&c), 1_000);
        assert_eq!(c.recorder().max_pending_history, vec![50]);
        // 1920*1080*4 = 8_294_400; 0.75 * 100_000_000 / 8_294_400 = 9
        assert_eq!(c.recheck_frame_budget(Some(100_000_000)), Some(9));
        assert_eq!(c.recorder().max_pending_history, vec![50, 9]);
        // Memory disappears -> fallback 50.
        assert_eq!(c.recheck_frame_budget(None), Some(50));
    }

    #[test]
    fn poll_backend_events_drains_fake_backend() {
        let mut c = controller(
            FakeBackend::available(),
            FakeRecorder::default(),
            Err(WindowInfoError::Cancelled),
        );
        let mut req = request(RecordingMode::Region, output("r.webm"));
        req.options.region = Some(RectF::new(0.0, 0.0, 100.0, 100.0));
        c.start_recording(req);
        let stream = c.active_stream().unwrap();
        c.backend_mut().events.push_back(StreamEvent::Created {
            stream,
            node_id: 42,
            object_serial: None,
        });
        let events = c.poll_backend_events(5_000);
        assert!(events.contains(&RecordEvent::RecordingStateChanged(
            RecordingState::Recording
        )));
        assert_eq!(c.active_recording().unwrap().node_id, 42);

        c.backend_mut().poll_error = Some(RecordError::StreamFailed("bus error".into()));
        let events = c.poll_backend_events(5_100);
        assert_eq!(
            events,
            vec![
                RecordEvent::RecordingStateChanged(RecordingState::NotRecording),
                RecordEvent::RecordedTimeChanged(0),
                RecordEvent::RecordingFailed("bus error".into()),
            ]
        );
    }
}
