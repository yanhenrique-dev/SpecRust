//! QML singletons `SpectacleCore`, `VideoPlatform` e `ImagePlatform` para a
//! casca F3 (backend fake). A captura/gravação/exportação reais entram em
//! F4/F5; aqui ficam as propriedades e invokables lidos por `DialogPage`,
//! `CaptureOverlay` e `ViewerPage`.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QString, QUrl, QVariant};
use spectacle_record::RecordingState as SessionState;
use spectacle_record_kwin::RecordEvent;

use crate::recording::{self, RecordingRuntime, RecordingSettings};

pub const DEFAULT_GRAB_MODES: i32 = 1 | 2 | 4 | 8 | 64; // AllScreens|CurrentScreen|ActiveWindow|WindowUnderCursor|PerScreenImageNative
pub const DEFAULT_SHUTTER_MODES: i32 = 1 | 2; // Immediate|OnClick
pub const DEFAULT_RECORDING_MODES: i32 = 1 | 2 | 4; // Screen|Window|Region
pub const DEFAULT_FORMATS: i32 = 1 | 2 | 4 | 8; // WebM|MP4|WebP|GIF

static CURRENT_GRAB_MODES: AtomicI32 = AtomicI32::new(DEFAULT_GRAB_MODES);
static CURRENT_SHUTTER_MODES: AtomicI32 = AtomicI32::new(DEFAULT_SHUTTER_MODES);
static CURRENT_RECORDING_MODES: AtomicI32 = AtomicI32::new(DEFAULT_RECORDING_MODES);
static CURRENT_FORMATS: AtomicI32 = AtomicI32::new(DEFAULT_FORMATS);

/// Modos atuais da plataforma fake (espelho usado por modelos/menus até a
/// fiação com os backends reais na F4/F5).
pub fn current_grab_modes() -> i32 {
    CURRENT_GRAB_MODES.load(Ordering::Relaxed)
}

pub fn current_shutter_modes() -> i32 {
    CURRENT_SHUTTER_MODES.load(Ordering::Relaxed)
}

pub fn current_recording_modes() -> i32 {
    CURRENT_RECORDING_MODES.load(Ordering::Relaxed)
}

pub fn current_formats() -> i32 {
    CURRENT_FORMATS.load(Ordering::Relaxed)
}

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/core_factory.h");
        #[cxx_name = "spectacle_qt_create_video_platform_object"]
        fn create_video_platform_object() -> usize;
        #[cxx_name = "spectacle_qt_destroy_video_platform_object"]
        fn destroy_video_platform_object(video_platform: usize);
        #[cxx_name = "spectacle_qt_broadcast_capture_modes"]
        fn broadcast_capture_modes(modes: i32);
        #[cxx_name = "spectacle_qt_broadcast_recording_modes"]
        fn broadcast_recording_modes(modes: i32);
        #[cxx_name = "spectacle_qt_broadcast_video_formats"]
        fn broadcast_video_formats(formats: i32);
        #[cxx_name = "spectacle_qt_register_spectacle_core"]
        fn register_spectacle_core(core: usize);
        #[cxx_name = "spectacle_qt_core_update_recorded_time"]
        fn core_update_recorded_time(ms: i64, text: &QString);
        #[cxx_name = "spectacle_qt_core_set_recording_video"]
        fn core_set_recording_video(path: &QString);
        #[cxx_name = "spectacle_qt_export_manager_export_recording"]
        fn export_manager_export_recording(input_url: &QString, mode_label: &QString) -> QString;
        #[cxx_name = "spectacle_qt_inline_message_push_text"]
        fn inline_message_push_text(text: &QString, message_type: i32, subtype: i32);
    }

    #[qenum(VideoPlatform)]
    enum RecordingMode {
        NoRecordingModes,
        Screen,
        Window,
        ReservedBit3,
        Region,
    }

    #[qenum(VideoPlatform)]
    enum Format {
        NoFormat,
        WebM_VP9,
        MP4_H264,
        ReservedBit3,
        WebP,
        ReservedBit5,
        ReservedBit6,
        ReservedBit7,
        Gif,
    }

    #[qenum(ImagePlatform)]
    enum ShutterMode {
        NoShutter,
        Immediate,
        OnClick,
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, isRecording, READ, NOTIFY)]
        #[qproperty(i32, supportedRecordingModes, READ, NOTIFY)]
        #[qproperty(i32, supportedFormats, READ, NOTIFY)]
        #[qproperty(i32, recordingState, READ, NOTIFY)]
        #[qproperty(i64, recordedTime, READ, NOTIFY)]
        type VideoPlatform = super::VideoPlatformRust;

        #[qinvokable]
        #[cxx_name = "formatSupportsAudio"]
        fn format_supports_audio(&self, format: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "formatForPath"]
        fn format_for_path(&self, path: &QString) -> i32;

        #[qinvokable]
        #[cxx_name = "setFakeModes"]
        fn set_fake_modes(self: Pin<&mut Self>, recording_modes: i32, formats: i32);

        #[qinvokable]
        #[cxx_name = "startRecording"]
        fn start_recording(self: Pin<&mut Self>, mode: i32, withPointer: bool);

        #[qinvokable]
        #[cxx_name = "finishRecording"]
        fn finish_recording(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "recordingTick"]
        fn recording_tick(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "setFakeRecording"]
        fn set_fake_recording(self: Pin<&mut Self>, enabled: bool);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(i32, supportedGrabModes, READ, NOTIFY)]
        #[qproperty(i32, supportedShutterModes, READ, NOTIFY)]
        type ImagePlatform = super::ImagePlatformRust;

        #[qinvokable]
        #[cxx_name = "setFakeModes"]
        fn set_fake_modes(self: Pin<&mut Self>, grab_modes: i32, shutter_modes: i32);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, videoMode, READ, WRITE, NOTIFY)]
        #[qproperty(bool, ocrAvailable)]
        #[qproperty(i32, ocrStatus)]
        #[qproperty(*mut VideoPlatform, videoPlatform, READ, CONSTANT)]
        #[qproperty(QVariant, annotationDocument, READ, WRITE, NOTIFY)]
        #[qproperty(i32, captureTimeRemaining)]
        #[qproperty(f64, captureProgress)]
        #[qproperty(QString, recordedTime, READ, NOTIFY)]
        #[qproperty(QUrl, currentVideo, READ, WRITE, NOTIFY)]
        type SpectacleCore = super::SpectacleCoreRust;

        #[qinvokable]
        #[cxx_name = "startOcrExtraction"]
        fn start_ocr_extraction(&self);

        #[qinvokable]
        #[cxx_name = "cancelScreenshot"]
        fn cancel_screenshot(&self);

        #[qinvokable]
        #[cxx_name = "takeNewScreenshot"]
        fn take_new_screenshot(&self);

        #[qinvokable]
        #[cxx_name = "startRecording"]
        fn start_recording(self: Pin<&mut Self>, mode: i32, withPointer: bool);

        #[qinvokable]
        #[cxx_name = "finishRecording"]
        fn finish_recording(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "recordingTick"]
        fn recording_tick(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "setFakeRecording"]
        fn set_fake_recording(self: Pin<&mut Self>, enabled: bool);

        #[qinvokable]
        #[cxx_name = "setRecordedTimeMs"]
        fn set_recorded_time_ms(self: Pin<&mut Self>, ms: i64, text: &QString);

        #[qinvokable]
        #[cxx_name = "setRecordingVideoUrl"]
        fn set_recording_video_url(self: Pin<&mut Self>, path: &QString);

        #[qinvokable]
        #[cxx_name = "timeFromMilliseconds"]
        fn time_from_milliseconds(&self, milliseconds: i64) -> QString;
    }

    impl cxx_qt::Initialize for SpectacleCore {}
}

#[allow(non_snake_case)]
pub struct VideoPlatformRust {
    pub isRecording: bool,
    pub supportedRecordingModes: i32,
    pub supportedFormats: i32,
    pub recordingState: i32,
    pub recordedTime: i64,
    runtime: RecordingRuntime,
}

impl Default for VideoPlatformRust {
    fn default() -> Self {
        Self {
            isRecording: false,
            supportedRecordingModes: crate::core::DEFAULT_RECORDING_MODES,
            supportedFormats: crate::core::DEFAULT_FORMATS,
            recordingState: 0,
            recordedTime: 0,
            runtime: RecordingRuntime::new(),
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn video_platform_owner(mut obj: Pin<&mut qobject::VideoPlatform>) -> usize {
    let pinned: Pin<&mut cxx_qt::QObject> = obj.as_mut().upcast_pin();
    let object: &cxx_qt::QObject = &pinned;
    object as *const cxx_qt::QObject as usize
}

impl qobject::VideoPlatform {
    pub fn set_fake_modes(mut self: Pin<&mut Self>, recording_modes: i32, formats: i32) {
        if *self.supportedRecordingModes() != recording_modes {
            self.as_mut().rust_mut().supportedRecordingModes = recording_modes;
            CURRENT_RECORDING_MODES.store(recording_modes, Ordering::Relaxed);
            self.as_mut().supportedRecordingModes_changed();
            qobject::broadcast_recording_modes(recording_modes);
        }
        if *self.supportedFormats() != formats {
            self.as_mut().rust_mut().supportedFormats = formats;
            CURRENT_FORMATS.store(formats, Ordering::Relaxed);
            self.as_mut().supportedFormats_changed();
            qobject::broadcast_video_formats(formats);
        }
    }

    pub fn format_supports_audio(&self, format: i32) -> bool {
        spectacle_record::format_supports_audio_bits(format)
    }

    pub fn format_for_path(&self, path: &QString) -> i32 {
        let path = String::from(path);
        spectacle_record::format_for_path_bits(&path)
    }

    pub fn start_recording(mut self: Pin<&mut Self>, mode: i32, with_pointer: bool) {
        let owner = video_platform_owner(self.as_mut());
        let settings = crate::config::load_settings();
        let recording_settings = RecordingSettings {
            format: settings.video_save.preferred_video_format,
            record_system_audio: settings.gui.video_record_system_audio,
            record_microphone: settings.gui.video_record_microphone,
        };
        let events = {
            let mut rust = self.as_mut().rust_mut();
            rust.runtime.start(mode, with_pointer, recording_settings)
        };
        self.as_mut().apply_recording_events(owner, &events);
    }

    pub fn finish_recording(mut self: Pin<&mut Self>) {
        let owner = video_platform_owner(self.as_mut());
        let events = {
            let mut rust = self.as_mut().rust_mut();
            rust.runtime.finish()
        };
        self.as_mut().apply_recording_events(owner, &events);
        let now = now_ms();
        let tick_events = {
            let mut rust = self.as_mut().rust_mut();
            rust.runtime.tick(now)
        };
        self.as_mut().apply_recording_events(owner, &tick_events);
    }

    pub fn recording_tick(mut self: Pin<&mut Self>) {
        let owner = video_platform_owner(self.as_mut());
        let now = now_ms();
        let events = {
            let mut rust = self.as_mut().rust_mut();
            rust.runtime.tick(now)
        };
        self.as_mut().apply_recording_events(owner, &events);
    }

    pub fn set_fake_recording(mut self: Pin<&mut Self>, enabled: bool) {
        let owner = video_platform_owner(self.as_mut());
        recording::timer_stop(owner);
        recording::tray_update(owner, 0, false, "");
        {
            let mut rust = self.as_mut().rust_mut();
            rust.runtime.set_fake(enabled);
            rust.recordingState = 0;
            rust.isRecording = false;
            rust.recordedTime = 0;
        }
        self.as_mut().recordingState_changed();
        self.as_mut().isRecording_changed();
        self.as_mut().recordedTime_changed();
        let text = QString::from("00:00");
        qobject::core_update_recorded_time(0, &text);
    }

    fn update_recorded_time(mut self: Pin<&mut Self>, ms: i64) {
        let changed = *self.recordedTime() != ms;
        if changed {
            self.as_mut().rust_mut().recordedTime = ms;
            self.as_mut().recordedTime_changed();
        }
        let text = QString::from(format_duration(ms).as_str());
        qobject::core_update_recorded_time(ms, &text);
    }

    fn apply_recording_events(mut self: Pin<&mut Self>, owner: usize, events: &[RecordEvent]) {
        let mut new_state: Option<i32> = None;
        let mut new_time: Option<i64> = None;
        for event in events {
            match event {
                RecordEvent::RegionRequested => {
                    eprintln!("RECORDING_EVENT region requested");
                }
                RecordEvent::RecordingCanceled(message) => {
                    eprintln!("RECORDING_EVENT canceled: {message}");
                    new_state = Some(0);
                }
                RecordEvent::RecordingFailed(message) => {
                    eprintln!("RECORDING_EVENT failed: {message}");
                    let text = QString::from(message.as_str());
                    qobject::inline_message_push_text(&text, 2, 0);
                    new_state = Some(0);
                }
                RecordEvent::RecordingSaved(path) => {
                    let temp_text = path.to_string_lossy().into_owned();
                    let temp_q = QString::from(temp_text.as_str());
                    let mode_label = match self.as_ref().rust().runtime.mode() {
                        Some(mode) => spectacle_record::recording_mode_label(mode),
                        None => "Full Screen",
                    };
                    let label_q = QString::from(mode_label);
                    let exported = qobject::export_manager_export_recording(&temp_q, &label_q);
                    let exported_text = String::from(&exported);
                    if exported_text.is_empty() {
                        eprintln!("RECORDING_EVENT saved: {temp_text}");
                        qobject::core_set_recording_video(&temp_q);
                    } else {
                        eprintln!("RECORDING_EVENT saved+exported: {exported_text}");
                        let local = spectacle_config::settings::file_url_to_path(&exported_text);
                        let local_text = local.to_string_lossy().into_owned();
                        let exported_q = QString::from(local_text.as_str());
                        qobject::core_set_recording_video(&exported_q);
                    }
                }
                RecordEvent::RecordingStateChanged(state) => {
                    new_state = Some(match state {
                        SessionState::NotRecording => 0,
                        SessionState::Recording => 1,
                        SessionState::Rendering => 2,
                        SessionState::Finished => 3,
                    });
                }
                RecordEvent::RecordedTimeChanged(ms) => {
                    new_time = Some(*ms);
                }
            }
        }
        if let Some(ms) = new_time {
            self.as_mut().update_recorded_time(ms);
        }
        let current_time = *self.recordedTime();
        if let Some(state) = new_state {
            let with_audio = self.as_ref().rust().runtime.is_recording_audio();
            let previous_state = *self.recordingState();
            let is_recording = state == 1;
            let state_changed = previous_state != state;
            {
                let mut rust = self.as_mut().rust_mut();
                rust.recordingState = state;
                rust.isRecording = is_recording;
            }
            if state_changed {
                self.as_mut().recordingState_changed();
                self.as_mut().isRecording_changed();
                recording::notification_state(state);
            }
            match state {
                1 => {
                    if state_changed {
                        recording::notify_started(with_audio);
                        recording::timer_start(owner, 1000);
                    }
                    let subtitle = format!(
                        "Time recorded: {}\nClick to finish recording",
                        format_duration(current_time)
                    );
                    recording::tray_update(owner, 1, with_audio, &subtitle);
                }
                2 => {
                    if state_changed {
                        recording::notify_save_in_progress();
                    }
                    let subtitle = format!(
                        "Time recorded: {}\nClick to stop rendering early (this will lose data)",
                        format_duration(current_time)
                    );
                    recording::tray_update(owner, 2, with_audio, &subtitle);
                }
                _ => {
                    if previous_state != 0 || state == 0 {
                        recording::timer_stop(owner);
                        recording::tray_update(owner, 0, false, "");
                    }
                }
            }
        } else if let Some(ms) = new_time
            && *self.recordingState() == 1
        {
            let with_audio = self.as_ref().rust().runtime.is_recording_audio();
            let subtitle = format!(
                "Time recorded: {}\nClick to finish recording",
                format_duration(ms)
            );
            recording::tray_update(owner, 1, with_audio, &subtitle);
        }
    }
}

#[allow(non_snake_case)]
pub struct ImagePlatformRust {
    pub supportedGrabModes: i32,
    pub supportedShutterModes: i32,
}

impl Default for ImagePlatformRust {
    fn default() -> Self {
        Self {
            supportedGrabModes: crate::core::DEFAULT_GRAB_MODES,
            supportedShutterModes: crate::core::DEFAULT_SHUTTER_MODES,
        }
    }
}

impl qobject::ImagePlatform {
    pub fn set_fake_modes(mut self: Pin<&mut Self>, grab_modes: i32, shutter_modes: i32) {
        if *self.supportedGrabModes() != grab_modes {
            self.as_mut().rust_mut().supportedGrabModes = grab_modes;
            CURRENT_GRAB_MODES.store(grab_modes, Ordering::Relaxed);
            self.as_mut().supportedGrabModes_changed();
            qobject::broadcast_capture_modes(grab_modes);
        }
        if *self.supportedShutterModes() != shutter_modes {
            self.as_mut().rust_mut().supportedShutterModes = shutter_modes;
            CURRENT_SHUTTER_MODES.store(shutter_modes, Ordering::Relaxed);
            self.as_mut().supportedShutterModes_changed();
        }
    }
}

#[allow(non_snake_case)]
pub struct SpectacleCoreRust {
    pub videoMode: bool,
    pub ocrAvailable: bool,
    pub ocrStatus: i32,
    pub videoPlatform: *mut qobject::VideoPlatform,
    pub annotationDocument: QVariant,
    pub captureTimeRemaining: i32,
    pub captureProgress: f64,
    pub recordedTime: QString,
    pub currentVideo: QUrl,
}

impl Default for SpectacleCoreRust {
    fn default() -> Self {
        Self {
            videoMode: false,
            ocrAvailable: false,
            ocrStatus: 0,
            videoPlatform: std::ptr::null_mut(),
            annotationDocument: QVariant::default(),
            captureTimeRemaining: 0,
            captureProgress: 0.0,
            recordedTime: QString::from("00:00"),
            currentVideo: QUrl::default(),
        }
    }
}

impl Drop for SpectacleCoreRust {
    fn drop(&mut self) {
        if !self.videoPlatform.is_null() {
            let raw = self.videoPlatform as usize;
            self.videoPlatform = std::ptr::null_mut();
            qobject::destroy_video_platform_object(raw);
        }
    }
}

impl cxx_qt::Initialize for qobject::SpectacleCore {
    fn initialize(mut self: Pin<&mut Self>) {
        let video = qobject::create_video_platform_object() as *mut qobject::VideoPlatform;
        let owner = {
            let pinned: Pin<&mut cxx_qt::QObject> = self.as_mut().upcast_pin();
            let object: &cxx_qt::QObject = &pinned;
            object as *const cxx_qt::QObject as usize
        };
        qobject::register_spectacle_core(owner);
        self.as_mut().rust_mut().videoPlatform = video;
    }
}

fn format_duration(milliseconds: i64) -> String {
    spectacle_record::format_duration(milliseconds)
}

impl qobject::SpectacleCore {
    pub fn start_ocr_extraction(&self) {}
    pub fn cancel_screenshot(&self) {}
    pub fn take_new_screenshot(&self) {}
    pub fn start_recording(self: Pin<&mut Self>, mode: i32, with_pointer: bool) {
        let pointer = self.as_ref().rust().videoPlatform;
        if !pointer.is_null() {
            let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
            video_platform.start_recording(mode, with_pointer);
        }
    }
    pub fn finish_recording(self: Pin<&mut Self>) {
        let pointer = self.as_ref().rust().videoPlatform;
        if !pointer.is_null() {
            let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
            video_platform.finish_recording();
        }
    }
    pub fn recording_tick(self: Pin<&mut Self>) {
        let pointer = self.as_ref().rust().videoPlatform;
        if !pointer.is_null() {
            let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
            video_platform.recording_tick();
        }
    }
    pub fn set_fake_recording(self: Pin<&mut Self>, enabled: bool) {
        let pointer = self.as_ref().rust().videoPlatform;
        if !pointer.is_null() {
            let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
            video_platform.set_fake_recording(enabled);
        }
    }
    pub fn set_recorded_time_ms(mut self: Pin<&mut Self>, _ms: i64, text: &QString) {
        let new_text = text.clone();
        if self.as_ref().rust().recordedTime != new_text {
            self.as_mut().rust_mut().recordedTime = new_text;
            self.as_mut().recordedTime_changed();
        }
    }
    pub fn set_recording_video_url(mut self: Pin<&mut Self>, path: &QString) {
        let path = String::from(path);
        let local_path = if path.starts_with("file://") {
            spectacle_config::settings::file_url_to_path(&path)
                .to_string_lossy()
                .into_owned()
        } else {
            path
        };
        let url = QUrl::from_local_file(&QString::from(local_path.as_str()));
        let video_mode = !local_path.is_empty();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.videoMode = video_mode;
            rust.currentVideo = url;
        }
        self.as_mut().videoMode_changed();
        self.as_mut().currentVideo_changed();
    }
    pub fn time_from_milliseconds(&self, milliseconds: i64) -> QString {
        QString::from(format_duration(milliseconds).as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::format_duration;

    #[test]
    fn duration_format_folds_hours_like_kformat() {
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(65_000), "01:05");
        assert_eq!(format_duration(3_665_000), "01:01:05");
        assert_eq!(format_duration(-5), "00:00");
    }
}
