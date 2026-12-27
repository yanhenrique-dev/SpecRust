//! Runtime de gravação (F5.3): liga `spectacle-record-kwin::RecordingController`
//! ao `KpipewireRecorder` real (shim C++) e ao backend Wayland/KWin, com um
//! transporte fake para os probes offscreen.
#![allow(unsafe_code)]
#![allow(non_snake_case)]
#![allow(clippy::too_many_arguments)]

use std::cell::Cell;
use std::collections::VecDeque;
use std::path::PathBuf;

use cxx_qt_lib::QString;
use spectacle_domain::VideoFormat;
use spectacle_export::TempWorkspace;
use spectacle_record::{Encoder, RecordingMode, RecordingState, recording_mode_for_bit};
use spectacle_record_kwin::{
    KWinWindowInfoClient, RecordError, RecordEvent, Recorder, RecorderConfig, RecorderState,
    RecordingController, ScreencastBackend, StreamEvent, StreamId, StreamRequest,
    WaylandScreencast, WindowInfo, WindowInfoError, WindowInfoProvider,
};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    unsafe extern "C++" {
        include!("spectacle-qt/cpp/recording_shim.h");
        fn spectacle_qt_kpipewire_available() -> bool;
        fn spectacle_qt_kpipewire_suggested_encoders_mask() -> i32;
        fn spectacle_qt_kpipewire_create() -> usize;
        fn spectacle_qt_kpipewire_destroy(handle: usize);
        fn spectacle_qt_kpipewire_state(handle: usize) -> i32;
        fn spectacle_qt_kpipewire_configure(
            handle: usize,
            output: &QString,
            encoder: i32,
            system_audio: bool,
            microphone: bool,
            max_pending_frames: i32,
            node_id: u32,
            object_serial: u64,
        );
        fn spectacle_qt_kpipewire_start(handle: usize);
        fn spectacle_qt_kpipewire_stop(handle: usize);
        fn spectacle_qt_kpipewire_set_max_pending(handle: usize, frames: i32);
        fn spectacle_qt_kpipewire_is_recording_audio(handle: usize) -> bool;

        fn spectacle_qt_recording_screens_json() -> QString;
        fn spectacle_qt_recording_cursor_x() -> i32;
        fn spectacle_qt_recording_cursor_y() -> i32;
        fn spectacle_qt_recording_timer_start(owner: usize, interval_ms: i32);
        fn spectacle_qt_recording_timer_stop(owner: usize);

        fn spectacle_qt_recording_notify_started(with_audio: bool);
        fn spectacle_qt_recording_notify_save_in_progress();
        fn spectacle_qt_recording_notification_state(state: i32);
        fn spectacle_qt_recording_notification_count() -> i32;
        fn spectacle_qt_recording_last_notification_event() -> QString;
        fn spectacle_qt_recording_last_notification_title() -> QString;
        fn spectacle_qt_recording_last_notification_text() -> QString;

        fn spectacle_qt_recording_tray_update(
            owner: usize,
            state: i32,
            with_audio: bool,
            subtitle: &QString,
        );
        fn spectacle_qt_recording_tray_active() -> bool;
        fn spectacle_qt_recording_tray_title() -> QString;
        fn spectacle_qt_recording_tray_subtitle() -> QString;
        fn spectacle_qt_recording_tray_icon_mode() -> QString;
        fn spectacle_qt_recording_tray_icon_name() -> QString;
        fn spectacle_qt_recording_tray_fallback_message() -> bool;
        fn spectacle_qt_recording_webp_supported() -> bool;
        fn spectacle_qt_recording_tray_activate();

        fn spectacle_qt_recording_platform_name() -> QString;
        fn spectacle_qt_recording_desktop_file() -> QString;
        fn spectacle_qt_recording_minimize_intersecting(x: i32, y: i32, width: i32, height: i32);
        fn spectacle_qt_recording_minimized_count() -> i32;
        fn spectacle_qt_recording_minimized_names() -> QString;
        fn spectacle_qt_recording_reset_minimized_log();
        fn spectacle_qt_recording_locker_set(active: bool);
        fn spectacle_qt_recording_locker_active() -> bool;
    }
}

/// Encoder codes passed to the C++ shim.
const ENCODER_VP9: i32 = 1;
const ENCODER_H264_MAIN: i32 = 2;
const ENCODER_H264_BASELINE: i32 = 3;
const ENCODER_WEBP: i32 = 4;
const ENCODER_GIF: i32 = 5;

/// Suggested-encoders bitmask returned by the shim.
const MASK_VP9: i32 = 1 << 0;
const MASK_H264_MAIN: i32 = 1 << 1;
const MASK_H264_BASELINE: i32 = 1 << 2;
const MASK_WEBP: i32 = 1 << 3;
const MASK_GIF: i32 = 1 << 4;

pub fn encoder_code(encoder: Encoder) -> i32 {
    match encoder {
        Encoder::NoEncoder => 0,
        Encoder::Vp9 => ENCODER_VP9,
        Encoder::H264Main => ENCODER_H264_MAIN,
        Encoder::H264Baseline => ENCODER_H264_BASELINE,
        Encoder::Webp => ENCODER_WEBP,
        Encoder::Gif => ENCODER_GIF,
    }
}

pub fn mask_to_encoders(mask: i32) -> Vec<Encoder> {
    let mut encoders = Vec::new();
    if mask & MASK_VP9 != 0 {
        encoders.push(Encoder::Vp9);
    }
    if mask & MASK_H264_MAIN != 0 {
        encoders.push(Encoder::H264Main);
    }
    if mask & MASK_H264_BASELINE != 0 {
        encoders.push(Encoder::H264Baseline);
    }
    if mask & MASK_WEBP != 0 {
        encoders.push(Encoder::Webp);
    }
    if mask & MASK_GIF != 0 {
        encoders.push(Encoder::Gif);
    }
    encoders
}

/// Parse the tab-separated screen lines emitted by `recording_shim.cpp`.
pub fn parse_screens(text: &str) -> Vec<spectacle_record_kwin::ScreenInfo> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let name = parts.next()?.to_string();
            let x = parts.next()?.parse().ok()?;
            let y = parts.next()?.parse().ok()?;
            let width = parts.next()?.parse().ok()?;
            let height = parts.next()?.parse().ok()?;
            let device_pixel_ratio = parts.next()?.parse().ok()?;
            let output_index = parts.next()?.parse().ok()?;
            Some(spectacle_record_kwin::ScreenInfo {
                name,
                x,
                y,
                width,
                height,
                device_pixel_ratio,
                output_index,
            })
        })
        .collect()
}

pub fn load_environment() -> ((i32, i32), Vec<spectacle_record_kwin::ScreenInfo>) {
    let cursor = (
        ffi::spectacle_qt_recording_cursor_x(),
        ffi::spectacle_qt_recording_cursor_y(),
    );
    let screens = String::from(&ffi::spectacle_qt_recording_screens_json());
    (cursor, parse_screens(&screens))
}

/// Real KPipeWire-backed `Recorder`.
pub struct KpipewireRecorder {
    handle: usize,
}

impl KpipewireRecorder {
    pub fn new() -> Self {
        Self {
            handle: ffi::spectacle_qt_kpipewire_create(),
        }
    }

    pub fn available() -> bool {
        ffi::spectacle_qt_kpipewire_available() && ffi::spectacle_qt_kpipewire_create() != 0
    }
}

impl Default for KpipewireRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for KpipewireRecorder {
    fn drop(&mut self) {
        if self.handle != 0 {
            ffi::spectacle_qt_kpipewire_destroy(self.handle);
            self.handle = 0;
        }
    }
}

impl Recorder for KpipewireRecorder {
    fn state(&self) -> RecorderState {
        RecorderState::from_raw(ffi::spectacle_qt_kpipewire_state(self.handle))
            .unwrap_or(RecorderState::Idle)
    }

    fn suggested_encoders(&self) -> Vec<Encoder> {
        mask_to_encoders(ffi::spectacle_qt_kpipewire_suggested_encoders_mask())
    }

    fn configure(&mut self, config: &RecorderConfig) -> Result<(), RecordError> {
        if self.handle == 0 {
            return Err(RecordError::Recorder(
                "KPipeWire recorder is not available".to_string(),
            ));
        }
        let output = QString::from(config.output_path.to_string_lossy().as_ref());
        ffi::spectacle_qt_kpipewire_configure(
            self.handle,
            &output,
            encoder_code(config.encoder),
            config.system_audio,
            config.microphone,
            config.max_pending_frames as i32,
            config.node_id.unwrap_or(0),
            config.object_serial.unwrap_or(0),
        );
        Ok(())
    }

    fn start(&mut self) -> Result<(), RecordError> {
        if self.handle == 0 {
            return Err(RecordError::Recorder(
                "KPipeWire recorder is not available".to_string(),
            ));
        }
        ffi::spectacle_qt_kpipewire_start(self.handle);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), RecordError> {
        if self.handle != 0 {
            ffi::spectacle_qt_kpipewire_stop(self.handle);
        }
        Ok(())
    }

    fn set_max_pending_frames(&mut self, frames: u32) {
        if self.handle != 0 {
            ffi::spectacle_qt_kpipewire_set_max_pending(self.handle, frames as i32);
        }
    }

    fn is_recording_audio(&self) -> bool {
        self.handle != 0 && ffi::spectacle_qt_kpipewire_is_recording_audio(self.handle)
    }
}

/// Real Wayland backend; `None` when there is no KWin screencast global.
pub struct WaylandBackend {
    inner: Option<WaylandScreencast>,
}

impl WaylandBackend {
    pub fn new() -> Self {
        Self {
            inner: WaylandScreencast::connect().ok(),
        }
    }
}

impl Default for WaylandBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreencastBackend for WaylandBackend {
    fn is_available(&self) -> bool {
        self.inner.is_some()
    }

    fn supports_region_autoscale(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|backend| backend.supports_region_autoscale())
    }

    fn request_stream(&mut self, request: StreamRequest) -> Result<StreamId, RecordError> {
        match &mut self.inner {
            Some(inner) => inner.request_stream(request),
            None => Err(RecordError::backend_unavailable()),
        }
    }

    fn close_stream(&mut self, stream: StreamId) {
        if let Some(inner) = &mut self.inner {
            inner.close_stream(stream);
        }
    }

    fn poll_events(&mut self) -> Result<Vec<StreamEvent>, RecordError> {
        match &mut self.inner {
            Some(inner) => inner.poll_events(),
            None => Ok(Vec::new()),
        }
    }
}

struct FakeScreencast {
    requests: Vec<StreamRequest>,
    events: VecDeque<StreamEvent>,
    next_id: StreamId,
}

impl FakeScreencast {
    fn new() -> Self {
        Self {
            requests: Vec::new(),
            events: VecDeque::new(),
            next_id: 1,
        }
    }
}

impl ScreencastBackend for FakeScreencast {
    fn is_available(&self) -> bool {
        true
    }

    fn supports_region_autoscale(&self) -> bool {
        true
    }

    fn request_stream(&mut self, request: StreamRequest) -> Result<StreamId, RecordError> {
        let id = self.next_id;
        self.next_id += 1;
        self.requests.push(request);
        self.events.push_back(StreamEvent::Created {
            stream: id,
            node_id: 77,
            object_serial: Some(0x1234_5678),
        });
        Ok(id)
    }

    fn close_stream(&mut self, _stream: StreamId) {}

    fn poll_events(&mut self) -> Result<Vec<StreamEvent>, RecordError> {
        Ok(self.events.drain(..).collect())
    }
}

struct FakeRecorder {
    state: Cell<RecorderState>,
    render_polls: Cell<u8>,
    audio_active: Cell<bool>,
    suggested: Vec<Encoder>,
}

impl FakeRecorder {
    fn new() -> Self {
        Self {
            state: Cell::new(RecorderState::Idle),
            render_polls: Cell::new(0),
            audio_active: Cell::new(false),
            suggested: vec![
                Encoder::Vp9,
                Encoder::H264Main,
                Encoder::H264Baseline,
                Encoder::Webp,
                Encoder::Gif,
            ],
        }
    }
}

impl Recorder for FakeRecorder {
    fn state(&self) -> RecorderState {
        let state = self.state.get();
        if state == RecorderState::Rendering {
            if self.render_polls.get() > 0 {
                self.render_polls.set(self.render_polls.get() - 1);
                RecorderState::Rendering
            } else {
                self.state.set(RecorderState::Idle);
                RecorderState::Idle
            }
        } else {
            state
        }
    }

    fn suggested_encoders(&self) -> Vec<Encoder> {
        self.suggested.clone()
    }

    fn configure(&mut self, config: &RecorderConfig) -> Result<(), RecordError> {
        self.audio_active
            .set(config.system_audio || config.microphone);
        if let Some(parent) = config.output_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&config.output_path, b"fake-recording");
        Ok(())
    }

    fn start(&mut self) -> Result<(), RecordError> {
        self.state.set(RecorderState::Recording);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), RecordError> {
        self.state.set(RecorderState::Rendering);
        self.render_polls.set(1);
        self.audio_active.set(false);
        Ok(())
    }

    fn set_max_pending_frames(&mut self, _frames: u32) {}

    fn is_recording_audio(&self) -> bool {
        self.audio_active.get()
    }
}

struct KWinProvider;

impl WindowInfoProvider for KWinProvider {
    fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
        let client = KWinWindowInfoClient::connect()?;
        client.query_window_info()
    }
}

struct FakeProvider;

impl WindowInfoProvider for FakeProvider {
    fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
        Ok(WindowInfo {
            uuid: Some("{fake-window}".to_string()),
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            caption: Some("Fake Window".to_string()),
            desktop_file: Some("org.kde.spectacle.test".to_string()),
        })
    }
}

enum BackendImpl {
    Wayland(WaylandBackend),
    Fake(FakeScreencast),
}

pub struct RecordingBackend(BackendImpl);

impl ScreencastBackend for RecordingBackend {
    fn is_available(&self) -> bool {
        match &self.0 {
            BackendImpl::Wayland(inner) => inner.is_available(),
            BackendImpl::Fake(inner) => inner.is_available(),
        }
    }

    fn supports_region_autoscale(&self) -> bool {
        match &self.0 {
            BackendImpl::Wayland(inner) => inner.supports_region_autoscale(),
            BackendImpl::Fake(inner) => inner.supports_region_autoscale(),
        }
    }

    fn request_stream(&mut self, request: StreamRequest) -> Result<StreamId, RecordError> {
        match &mut self.0 {
            BackendImpl::Wayland(inner) => inner.request_stream(request),
            BackendImpl::Fake(inner) => inner.request_stream(request),
        }
    }

    fn close_stream(&mut self, stream: StreamId) {
        match &mut self.0 {
            BackendImpl::Wayland(inner) => inner.close_stream(stream),
            BackendImpl::Fake(inner) => inner.close_stream(stream),
        }
    }

    fn poll_events(&mut self) -> Result<Vec<StreamEvent>, RecordError> {
        match &mut self.0 {
            BackendImpl::Wayland(inner) => inner.poll_events(),
            BackendImpl::Fake(inner) => inner.poll_events(),
        }
    }
}

enum RecorderImpl {
    Kpipewire(KpipewireRecorder),
    Fake(FakeRecorder),
}

pub struct RecordingRecorder(RecorderImpl);

impl Recorder for RecordingRecorder {
    fn state(&self) -> RecorderState {
        match &self.0 {
            RecorderImpl::Kpipewire(inner) => inner.state(),
            RecorderImpl::Fake(inner) => inner.state(),
        }
    }

    fn suggested_encoders(&self) -> Vec<Encoder> {
        match &self.0 {
            RecorderImpl::Kpipewire(inner) => inner.suggested_encoders(),
            RecorderImpl::Fake(inner) => inner.suggested_encoders(),
        }
    }

    fn configure(&mut self, config: &RecorderConfig) -> Result<(), RecordError> {
        match &mut self.0 {
            RecorderImpl::Kpipewire(inner) => inner.configure(config),
            RecorderImpl::Fake(inner) => inner.configure(config),
        }
    }

    fn start(&mut self) -> Result<(), RecordError> {
        match &mut self.0 {
            RecorderImpl::Kpipewire(inner) => inner.start(),
            RecorderImpl::Fake(inner) => inner.start(),
        }
    }

    fn stop(&mut self) -> Result<(), RecordError> {
        match &mut self.0 {
            RecorderImpl::Kpipewire(inner) => inner.stop(),
            RecorderImpl::Fake(inner) => inner.stop(),
        }
    }

    fn set_max_pending_frames(&mut self, frames: u32) {
        match &mut self.0 {
            RecorderImpl::Kpipewire(inner) => inner.set_max_pending_frames(frames),
            RecorderImpl::Fake(inner) => inner.set_max_pending_frames(frames),
        }
    }

    fn is_recording_audio(&self) -> bool {
        match &self.0 {
            RecorderImpl::Kpipewire(inner) => inner.is_recording_audio(),
            RecorderImpl::Fake(inner) => inner.is_recording_audio(),
        }
    }
}

enum ProviderImpl {
    Real(KWinProvider),
    Fake(FakeProvider),
}

pub struct RecordingProvider(ProviderImpl);

impl WindowInfoProvider for RecordingProvider {
    fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
        match &self.0 {
            ProviderImpl::Real(inner) => inner.query_window_info(),
            ProviderImpl::Fake(inner) => inner.query_window_info(),
        }
    }
}

/// Settings snapshot passed from `VideoPlatform` to the runtime.
#[derive(Debug, Clone, Copy)]
pub struct RecordingSettings {
    pub format: VideoFormat,
    pub record_system_audio: bool,
    pub record_microphone: bool,
}

/// REC-32: X11/Null video platform error message. Under Wayland the runtime
/// proceeds to KWin screencasting; under X11 the upstream VideoPlatformNull
/// reports the localized message before trying any stream.
pub fn platform_recording_message(platform_name: &str) -> Option<&'static str> {
    let name = platform_name.to_ascii_lowercase();
    if name.contains("wayland") {
        None
    } else if name.contains("xcb") || name.contains("x11") {
        Some("Screen recording is not available on X11.")
    } else {
        None
    }
}

/// REC-17: parse `-o`/D-Bus output URL. Empty means template/temp workspace;
/// `file://` (optionally localhost) and plain paths are local files; other
/// schemes are rejected with the upstream message.
pub fn resolve_recording_output_url(output_url: &str) -> Result<PathBuf, String> {
    let trimmed = output_url.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        if rest.is_empty() {
            return Err(format!(
                "Failed to record: Output file URL is not a local file ({output_url})"
            ));
        }
        return Ok(PathBuf::from(rest));
    }
    if trimmed.contains("://") {
        return Err(format!(
            "Failed to record: Output file URL is not a local file ({output_url})"
        ));
    }
    if trimmed.is_empty() {
        return Err("Failed to record: Output file URL is not a local file ()".to_string());
    }
    Ok(PathBuf::from(trimmed))
}

/// REC-17: template filename used when no output URL was given. The file is
/// written inside the `Spectacle.XXXXXX` workspace and later moved to the
/// configured videos folder by `ExportManager::exportRecordedVideo`.
pub fn formatted_video_filename(
    template: &str,
    extension: &str,
    title: Option<&str>,
    timestamp: chrono::DateTime<chrono::Utc>,
) -> String {
    let formatted = if template.trim().is_empty() {
        "Screencast".to_string()
    } else {
        let mut list_files = |_path: &std::path::Path| Vec::<String>::new();
        spectacle_domain::filename_engine::format_filename(
            template,
            Some(timestamp),
            title,
            None,
            &crate::settings::QtLocaleDateFormatter,
            &mut list_files,
        )
    };
    if formatted.ends_with(&format!(".{extension}")) {
        formatted
    } else {
        format!("{formatted}.{extension}")
    }
}

/// Owns the recording controller/workspace and exposes high-level operations.
pub struct RecordingRuntime {
    controller: RecordingController<RecordingBackend, RecordingRecorder, RecordingProvider>,
    workspace: Option<TempWorkspace>,
    fake: bool,
    output_path: Option<PathBuf>,
    mode: Option<RecordingMode>,
}

impl Default for RecordingRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl RecordingRuntime {
    pub fn new() -> Self {
        Self::with_fake(false)
    }

    fn with_fake(fake: bool) -> Self {
        let backend = if fake {
            BackendImpl::Fake(FakeScreencast::new())
        } else {
            BackendImpl::Wayland(WaylandBackend::new())
        };
        let recorder = if fake {
            RecorderImpl::Fake(FakeRecorder::new())
        } else {
            RecorderImpl::Kpipewire(KpipewireRecorder::new())
        };
        let provider = if fake {
            ProviderImpl::Fake(FakeProvider)
        } else {
            ProviderImpl::Real(KWinProvider)
        };
        Self {
            controller: RecordingController::new(
                RecordingBackend(backend),
                RecordingRecorder(recorder),
                RecordingProvider(provider),
            ),
            workspace: None,
            fake,
            output_path: None,
            mode: None,
        }
    }

    pub fn set_fake(&mut self, fake: bool) {
        if self.fake != fake {
            *self = Self::with_fake(fake);
        }
    }

    pub fn is_fake(&self) -> bool {
        self.fake
    }

    pub fn start(
        &mut self,
        mode_bits: i32,
        with_pointer: bool,
        settings: RecordingSettings,
        output_url: Option<&str>,
        region: Option<(f64, f64, f64, f64)>,
    ) -> Vec<RecordEvent> {
        let Some(mode) = recording_mode_for_bit(mode_bits as u8) else {
            return vec![RecordEvent::RecordingCanceled(
                "Recording canceled: No recording mode".to_string(),
            )];
        };
        let extension = settings.format.extension();
        let output_path = match output_url.map(str::trim).filter(|value| !value.is_empty()) {
            Some(url) => match resolve_recording_output_url(url) {
                Ok(path) => path,
                Err(message) => return vec![RecordEvent::RecordingFailed(message)],
            },
            None => {
                let workspace = match &self.workspace {
                    Some(workspace) => workspace,
                    None => match TempWorkspace::create_in(&std::env::temp_dir()) {
                        Ok(workspace) => self.workspace.insert(workspace),
                        Err(error) => {
                            return vec![RecordEvent::RecordingFailed(format!(
                                "Failed to record: Could not create temporary directory ({error})"
                            ))];
                        }
                    },
                };
                let video_template = crate::config::load_settings()
                    .video_save
                    .video_filename_template;
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_millis() as i64)
                    .unwrap_or(0);
                let timestamp = chrono::TimeZone::timestamp_millis_opt(&chrono::Utc, now_ms)
                    .single()
                    .unwrap_or_else(|| {
                        chrono::TimeZone::timestamp_millis_opt(&chrono::Utc, 0)
                            .single()
                            .expect("epoch")
                    });
                let filename =
                    formatted_video_filename(&video_template, extension, None, timestamp);
                workspace.path().join(filename)
            }
        };
        let (cursor, screens) = load_environment();
        self.controller.set_environment(cursor, screens);
        let mut request =
            spectacle_record_kwin::RecordRequest::new(mode, output_path.clone(), settings.format);
        request.include_pointer = with_pointer;
        request.record_system_audio = settings.record_system_audio;
        request.record_microphone = settings.record_microphone;
        request.own_desktop_file = Some(String::from(&ffi::spectacle_qt_recording_desktop_file()))
            .filter(|value| !value.is_empty());
        if let Some((x, y, width, height)) = region {
            request.options.region =
                Some(spectacle_domain::geometry::RectF::new(x, y, width, height));
        }
        eprintln!(
            "RECORDING_EVENT output path={} mode={mode:?}",
            output_path.display()
        );
        self.output_path = Some(output_path);
        self.mode = Some(mode);
        self.controller.start_recording(request)
    }

    pub fn finish(&mut self) -> Vec<RecordEvent> {
        match self.controller.finish_recording() {
            Ok(()) => Vec::new(),
            Err(error) => vec![RecordEvent::RecordingFailed(error.to_string())],
        }
    }

    pub fn tick(&mut self, now_ms: i64) -> Vec<RecordEvent> {
        let mut events = self.controller.tick(now_ms);
        events.extend(self.controller.poll_backend_events(now_ms));
        events.extend(self.controller.poll_recorder_state(now_ms));
        events
    }

    pub fn state(&self) -> RecordingState {
        self.controller.session().state()
    }

    pub fn is_recording(&self) -> bool {
        self.controller.session().is_recording()
    }

    pub fn is_starting(&self) -> bool {
        self.controller.is_starting()
    }

    pub fn state_id(&self) -> RecordingState {
        self.controller.session().state()
    }

    pub fn recorded_time_ms(&self) -> i64 {
        self.controller.session().recorded_time_ms()
    }

    pub fn is_recording_audio(&self) -> bool {
        self.controller.is_recording_audio()
    }

    pub fn output_path(&self) -> Option<&PathBuf> {
        self.output_path.as_ref()
    }

    pub fn mode(&self) -> Option<RecordingMode> {
        self.mode
    }
}

// Timer/notification/tray bridge helpers used by VideoPlatform.
pub fn timer_start(owner: usize, interval_ms: i32) {
    ffi::spectacle_qt_recording_timer_start(owner, interval_ms);
}

pub fn timer_stop(owner: usize) {
    ffi::spectacle_qt_recording_timer_stop(owner);
}

pub fn notify_started(with_audio: bool) {
    ffi::spectacle_qt_recording_notify_started(with_audio);
}

pub fn notify_save_in_progress() {
    ffi::spectacle_qt_recording_notify_save_in_progress();
}

pub fn notification_state(state: i32) {
    ffi::spectacle_qt_recording_notification_state(state);
}

pub fn notification_count() -> i32 {
    ffi::spectacle_qt_recording_notification_count()
}

pub fn last_notification_event() -> String {
    String::from(&ffi::spectacle_qt_recording_last_notification_event())
}

pub fn last_notification_title() -> String {
    String::from(&ffi::spectacle_qt_recording_last_notification_title())
}

pub fn last_notification_text() -> String {
    String::from(&ffi::spectacle_qt_recording_last_notification_text())
}

pub fn tray_update(owner: usize, state: i32, with_audio: bool, subtitle: &str) {
    let subtitle_q = QString::from(subtitle);
    ffi::spectacle_qt_recording_tray_update(owner, state, with_audio, &subtitle_q);
}

pub fn tray_active() -> bool {
    ffi::spectacle_qt_recording_tray_active()
}

pub fn tray_title() -> String {
    String::from(&ffi::spectacle_qt_recording_tray_title())
}

pub fn tray_subtitle() -> String {
    String::from(&ffi::spectacle_qt_recording_tray_subtitle())
}

pub fn tray_icon_mode() -> String {
    String::from(&ffi::spectacle_qt_recording_tray_icon_mode())
}

pub fn tray_icon_name() -> String {
    String::from(&ffi::spectacle_qt_recording_tray_icon_name())
}

pub fn tray_fallback_message() -> bool {
    ffi::spectacle_qt_recording_tray_fallback_message()
}

pub fn webp_supported() -> bool {
    ffi::spectacle_qt_recording_webp_supported()
}

pub fn tray_activate() {
    ffi::spectacle_qt_recording_tray_activate();
}

pub fn platform_name() -> String {
    String::from(&ffi::spectacle_qt_recording_platform_name())
}

pub fn desktop_file() -> String {
    String::from(&ffi::spectacle_qt_recording_desktop_file())
}

pub fn minimize_intersecting(x: i32, y: i32, width: i32, height: i32) -> i32 {
    ffi::spectacle_qt_recording_minimize_intersecting(x, y, width, height);
    ffi::spectacle_qt_recording_minimized_count()
}

pub fn minimized_count() -> i32 {
    ffi::spectacle_qt_recording_minimized_count()
}

pub fn minimized_names() -> String {
    String::from(&ffi::spectacle_qt_recording_minimized_names())
}

pub fn reset_minimized_log() {
    ffi::spectacle_qt_recording_reset_minimized_log();
}

pub fn locker_set(active: bool) {
    ffi::spectacle_qt_recording_locker_set(active);
}

pub fn locker_active() -> bool {
    ffi::spectacle_qt_recording_locker_active()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_codes_match_shim_contract() {
        assert_eq!(encoder_code(Encoder::NoEncoder), 0);
        assert_eq!(encoder_code(Encoder::Vp9), 1);
        assert_eq!(encoder_code(Encoder::H264Main), 2);
        assert_eq!(encoder_code(Encoder::H264Baseline), 3);
        assert_eq!(encoder_code(Encoder::Webp), 4);
        assert_eq!(encoder_code(Encoder::Gif), 5);
    }

    #[test]
    fn suggested_mask_maps_to_encoders() {
        assert!(mask_to_encoders(0).is_empty());
        assert_eq!(
            mask_to_encoders(1 << 0 | 1 << 3),
            vec![Encoder::Vp9, Encoder::Webp]
        );
        assert_eq!(mask_to_encoders(0b11111).len(), 5);
    }

    #[test]
    fn platform_recording_message_blocks_x11_only() {
        assert_eq!(
            platform_recording_message("xcb"),
            Some("Screen recording is not available on X11.")
        );
        assert_eq!(
            platform_recording_message("X11"),
            Some("Screen recording is not available on X11.")
        );
        assert_eq!(platform_recording_message("wayland"), None);
        assert_eq!(platform_recording_message("offscreen"), None);
    }

    #[test]
    fn output_url_validation_accepts_local_and_rejects_remote() {
        assert_eq!(
            resolve_recording_output_url("file:///tmp/out.webm").unwrap(),
            PathBuf::from("/tmp/out.webm")
        );
        assert_eq!(
            resolve_recording_output_url("file://localhost/tmp/out.mp4").unwrap(),
            PathBuf::from("/tmp/out.mp4")
        );
        assert_eq!(
            resolve_recording_output_url("/tmp/raw.webm").unwrap(),
            PathBuf::from("/tmp/raw.webm")
        );
        assert!(
            resolve_recording_output_url("sftp://host/out.webm")
                .unwrap_err()
                .contains("Output file URL is not a local file")
        );
    }

    #[test]
    fn formatted_video_filename_uses_template_and_extension() {
        let timestamp = chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 12, 27, 12, 0, 0)
            .single()
            .unwrap();
        assert_eq!(
            formatted_video_filename("Clip_<yyyy><MM><dd>_<HH><mm><ss>", "webm", None, timestamp),
            "Clip_20261227_120000.webm"
        );
        assert_eq!(
            formatted_video_filename("", "mp4", None, timestamp),
            "Screencast.mp4"
        );
    }

    #[test]
    fn screens_text_parser_reads_tab_separated_lines() {
        let text = "HDMI-A-1\t0\t0\t1920\t1080\t1.5\t0\nDP-1\t1920\t0\t2560\t1440\t2\t1\n";
        let screens = parse_screens(text);
        assert_eq!(screens.len(), 2);
        assert_eq!(screens[0].name, "HDMI-A-1");
        assert_eq!(screens[0].width, 1920);
        assert_eq!(screens[0].device_pixel_ratio, 1.5);
        assert_eq!(screens[1].output_index, 1);
        assert!(parse_screens("bad-line").is_empty());
    }
}
