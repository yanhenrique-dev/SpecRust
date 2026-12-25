//! QML singletons `SpectacleCore`, `VideoPlatform` e `ImagePlatform` para a
//! casca F3 (backend fake). A captura/gravação/exportação reais entram em
//! F4/F5; aqui ficam as propriedades e invokables lidos por `DialogPage`,
//! `CaptureOverlay` e `ViewerPage`.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QUrl, QVariant};

pub const DEFAULT_GRAB_MODES: i32 = 1 | 2 | 4 | 8 | 64; // AllScreens|CurrentScreen|ActiveWindow|WindowUnderCursor|PerScreenImageNative
pub const DEFAULT_SHUTTER_MODES: i32 = 1 | 2; // Immediate|OnClick
pub const DEFAULT_RECORDING_MODES: i32 = 1 | 2 | 4; // Screen|Window|Region
pub const DEFAULT_FORMATS: i32 = 1 | 2 | 4 | 8; // WebM|MP4|WebP|GIF

static CURRENT_GRAB_MODES: AtomicI32 = AtomicI32::new(DEFAULT_GRAB_MODES);
static CURRENT_SHUTTER_MODES: AtomicI32 = AtomicI32::new(DEFAULT_SHUTTER_MODES);
static CURRENT_RECORDING_MODES: AtomicI32 = AtomicI32::new(DEFAULT_RECORDING_MODES);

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
        #[qproperty(bool, videoMode)]
        #[qproperty(bool, ocrAvailable)]
        #[qproperty(i32, ocrStatus)]
        #[qproperty(*mut VideoPlatform, videoPlatform, READ, CONSTANT)]
        #[qproperty(QVariant, annotationDocument, READ, WRITE, NOTIFY)]
        #[qproperty(i32, captureTimeRemaining)]
        #[qproperty(f64, captureProgress)]
        #[qproperty(QString, recordedTime)]
        #[qproperty(QUrl, currentVideo)]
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
        fn start_recording(&self, mode: i32, withPointer: bool);

        #[qinvokable]
        #[cxx_name = "finishRecording"]
        fn finish_recording(&self);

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
}

impl Default for VideoPlatformRust {
    fn default() -> Self {
        Self {
            isRecording: false,
            supportedRecordingModes: crate::core::DEFAULT_RECORDING_MODES,
            supportedFormats: crate::core::DEFAULT_FORMATS,
            recordingState: 0,
            recordedTime: 0,
        }
    }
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
            self.as_mut().supportedFormats_changed();
        }
    }

    pub fn format_supports_audio(&self, format: i32) -> bool {
        matches!(format, 1 | 2)
    }

    pub fn format_for_path(&self, path: &QString) -> i32 {
        let path = String::from(path).to_ascii_lowercase();
        let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        match ext {
            "webm" => 1,
            "mp4" => 2,
            "webp" => 4,
            "gif" => 8,
            _ => 0,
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
        self.as_mut().rust_mut().videoPlatform = video;
    }
}

fn format_duration(milliseconds: i64) -> String {
    let total_seconds = (milliseconds.max(0)) / 1000;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

impl qobject::SpectacleCore {
    pub fn start_ocr_extraction(&self) {}
    pub fn cancel_screenshot(&self) {}
    pub fn take_new_screenshot(&self) {}
    pub fn start_recording(&self, mode: i32, with_pointer: bool) {
        let _ = (mode, with_pointer);
    }
    pub fn finish_recording(&self) {}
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
