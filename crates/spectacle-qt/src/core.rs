//! Minimal QML singletons `SpectacleCore` and `VideoPlatform` for the F3
//! overlay shell. The full application actor/export/recording logic comes in
//! F4/F5; here they provide the properties the real `CaptureOverlay.qml` reads.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QVariant;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/core_factory.h");
        #[cxx_name = "spectacle_qt_create_video_platform_object"]
        fn create_video_platform_object() -> usize;
        #[cxx_name = "spectacle_qt_destroy_video_platform_object"]
        fn destroy_video_platform_object(video_platform: usize);
    }

    #[qenum(VideoPlatform)]
    enum RecordingMode {
        NoRecordingModes,
        Screen,
        Window,
        Region,
    }

    extern "RustQt" {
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
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        #[qproperty(bool, videoMode)]
        #[qproperty(bool, ocrAvailable)]
        #[qproperty(i32, ocrStatus)]
        #[qproperty(*mut VideoPlatform, videoPlatform, READ, CONSTANT)]
        #[qproperty(QVariant, annotationDocument, READ, WRITE, NOTIFY)]
        type SpectacleCore = super::SpectacleCoreRust;

        #[qinvokable]
        #[cxx_name = "startOcrExtraction"]
        fn start_ocr_extraction(&self);
    }

    impl cxx_qt::Initialize for SpectacleCore {}
}

#[allow(non_snake_case)]
#[derive(Default)]
pub struct VideoPlatformRust {
    pub isRecording: bool,
    pub supportedRecordingModes: i32,
    pub supportedFormats: i32,
    pub recordingState: i32,
    pub recordedTime: i64,
}

impl qobject::VideoPlatform {
    pub fn format_supports_audio(&self, format: i32) -> bool {
        matches!(format, 1 | 2)
    }
}

#[allow(non_snake_case)]
pub struct SpectacleCoreRust {
    pub videoMode: bool,
    pub ocrAvailable: bool,
    pub ocrStatus: i32,
    pub videoPlatform: *mut qobject::VideoPlatform,
    pub annotationDocument: QVariant,
}

impl Default for SpectacleCoreRust {
    fn default() -> Self {
        Self {
            videoMode: false,
            ocrAvailable: false,
            ocrStatus: 0,
            videoPlatform: std::ptr::null_mut(),
            annotationDocument: QVariant::default(),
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
        let ptr = qobject::create_video_platform_object() as *mut qobject::VideoPlatform;
        self.as_mut().rust_mut().videoPlatform = ptr;
    }
}

impl qobject::SpectacleCore {
    pub fn start_ocr_extraction(&self) {}
}
