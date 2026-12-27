//! QML singletons `SpectacleCore`, `VideoPlatform` e `ImagePlatform` para a
//! casca F3 (backend fake). A captura/gravação/exportação reais entram em
//! F4/F5; aqui ficam as propriedades e invokables lidos por `DialogPage`,
//! `CaptureOverlay` e `ViewerPage`.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use cxx_qt::CxxQtType;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QString, QStringList, QUrl, QVariant};
use spectacle_domain::ExportAction;
use spectacle_ocr::{
    CompletionOutcome, InitOutcome, InlineMessageSpec, OcrCoordinator, RecognitionRequest,
    RecognitionSignal,
};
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
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/core_factory.h");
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
        #[cxx_name = "spectacle_qt_inline_message_clear"]
        fn inline_message_clear();
        #[cxx_name = "spectacle_qt_inline_message_push_spec"]
        fn inline_message_push_spec(
            text: &QString,
            message_type: i32,
            subtype: i32,
            controls: i32,
            behaviors: i32,
        );
        #[cxx_name = "spectacle_qt_export_manager_image_valid"]
        fn export_manager_image_valid() -> bool;
        #[cxx_name = "spectacle_qt_export_manager_start_mode"]
        fn export_manager_start_mode() -> i32;
        #[cxx_name = "spectacle_qt_core_show_error_message"]
        fn report_core_error(message: &QString, start_mode: i32);
        #[cxx_name = "spectacle_qt_export_manager_current_image"]
        fn export_manager_current_image() -> QVariant;
        #[cxx_name = "spectacle_qt_export_manager_update_timestamp"]
        fn export_manager_update_timestamp();
        #[cxx_name = "spectacle_qt_selection_editor_accept"]
        fn selection_editor_accept(actions: i32) -> bool;
        #[cxx_name = "spectacle_qt_capture_windows_count"]
        fn capture_windows_count() -> i32;
        #[cxx_name = "spectacle_qt_core_show_viewer"]
        fn show_ocr_viewer();
        #[cxx_name = "spectacle_qt_core_set_viewer_title"]
        fn set_viewer_title(preset: i32, file_name: &QString);
        #[cxx_name = "spectacle_qt_core_set_viewer_annotating"]
        fn set_viewer_annotating(annotating: bool);
        #[cxx_name = "spectacle_qt_core_close_capture_windows"]
        fn close_capture_windows();
        #[cxx_name = "spectacle_qt_core_begin_recording_region"]
        fn core_begin_recording_region();
        #[cxx_name = "spectacle_qt_core_show_recording_overlays"]
        fn show_recording_overlays();
        #[cxx_name = "spectacle_qt_core_prepare_recording_overlays"]
        fn prepare_recording_overlays();
        #[cxx_name = "spectacle_qt_core_close_recording_overlays"]
        fn close_recording_overlays();
        #[cxx_name = "spectacle_qt_export_manager_auto_export_actions"]
        fn export_manager_auto_export_actions() -> i32;
        #[cxx_name = "spectacle_qt_export_manager_export_actions"]
        fn export_manager_export_actions(actions: i32, url: &QString) -> bool;
        #[cxx_name = "spectacle_qt_core_clipboard_set_text"]
        fn core_clipboard_set_text(text: &QString);
        #[cxx_name = "spectacle_qt_core_hold_event_loop"]
        fn core_hold_event_loop();
        #[cxx_name = "spectacle_qt_core_release_event_loop"]
        fn core_release_event_loop();
        #[cxx_name = "spectacle_qt_core_schedule_call"]
        fn core_schedule_call(owner: usize, delay_ms: i32, method: &QString);
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/annotation_shim.h");
        #[cxx_name = "spectacle_qt_annotation_new_capture_from_file"]
        fn annotation_new_capture_from_file(path: &QString) -> bool;
        #[cxx_name = "spectacle_qt_annotation_new_capture_from_image"]
        fn annotation_new_capture_from_image(image: &QVariant) -> bool;
        #[cxx_name = "spectacle_qt_annotation_sync_now"]
        fn annotation_sync_now() -> bool;
        #[cxx_name = "spectacle_qt_annotation_render_image"]
        fn annotation_render_image() -> QVariant;
        #[cxx_name = "spectacle_qt_annotation_crop_canvas"]
        fn annotation_crop_canvas(x: f64, y: f64, width: f64, height: f64) -> bool;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/ocr_shim.h");
        #[cxx_name = "spectacle_qt_ocr_init"]
        fn ocr_init(configured_languages: &QStringList);
        #[cxx_name = "spectacle_qt_ocr_set_languages"]
        fn ocr_set_languages(languages: &QStringList);
        #[cxx_name = "spectacle_qt_ocr_process_image"]
        fn ocr_process_image(image: &QVariant, languages: &QStringList);
        #[cxx_name = "spectacle_qt_ocr_set_fake"]
        fn ocr_set_fake(enabled: bool, text: &QString, success: bool, delay_ms: i32);
        #[cxx_name = "spectacle_qt_ocr_notify_text_extracted"]
        fn ocr_notify_text_extracted(text: &QString, notification_text: &QString);
        #[cxx_name = "spectacle_qt_ocr_language_map"]
        fn ocr_language_map(codes: &QStringList, names: &QStringList) -> QVariant;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/qlocale_shim.h");
        #[cxx_name = "qt_locale_native_language_name"]
        fn locale_native_language_name(iso_code: &QString) -> QString;
        #[cxx_name = "qt_locale_language_name"]
        fn locale_language_name(iso_code: &QString) -> QString;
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
        #[cxx_name = "startRecordingWithOutput"]
        fn start_recording_with_output(
            self: Pin<&mut Self>,
            mode: i32,
            withPointer: bool,
            outputUrl: &QString,
        );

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
        #[qproperty(bool, ocrAvailable, READ, NOTIFY)]
        #[qproperty(i32, ocrStatus, READ, NOTIFY)]
        #[qproperty(*mut VideoPlatform, videoPlatform, READ, CONSTANT)]
        #[qproperty(QVariant, annotationDocument, READ, WRITE, NOTIFY)]
        #[qproperty(i32, captureTimeRemaining)]
        #[qproperty(f64, captureProgress)]
        #[qproperty(QString, recordedTime, READ, NOTIFY)]
        #[qproperty(QUrl, currentVideo, READ, WRITE, NOTIFY)]
        type SpectacleCore = super::SpectacleCoreRust;

        #[qinvokable]
        #[cxx_name = "startOcrExtraction"]
        fn start_ocr_extraction(self: Pin<&mut Self>) -> bool;

        #[qinvokable]
        #[cxx_name = "startOcrExtractionWithLanguage"]
        fn start_ocr_extraction_with_language(
            self: Pin<&mut Self>,
            language_code: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "ocrAvailableLanguages"]
        fn ocr_available_languages(self: Pin<&mut Self>) -> QVariant;

        #[qinvokable]
        #[cxx_name = "ocrCurrentLanguageCode"]
        fn ocr_current_language_code(self: Pin<&mut Self>) -> QString;

        #[qinvokable]
        #[cxx_name = "setFakeOcr"]
        fn set_fake_ocr(
            self: Pin<&mut Self>,
            enabled: bool,
            text: &QString,
            success: bool,
            delay_ms: i32,
        );

        #[qinvokable]
        #[cxx_name = "ocrInitFinished"]
        fn ocr_init_finished(
            self: Pin<&mut Self>,
            success: bool,
            available: &QStringList,
            active: &QStringList,
        );

        #[qinvokable]
        #[cxx_name = "ocrLanguagesChanged"]
        fn ocr_languages_changed(self: Pin<&mut Self>, active: &QStringList, success: bool);

        #[qinvokable]
        #[cxx_name = "ocrImageProcessed"]
        fn ocr_image_processed(
            self: Pin<&mut Self>,
            text: &QString,
            active: &QStringList,
            success: bool,
        );

        #[qinvokable]
        #[cxx_name = "ocrTimeout"]
        fn ocr_timeout(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "ocrNotificationExpired"]
        fn ocr_notification_expired(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "ocrNotificationRelease"]
        fn ocr_notification_release(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "syncExportImage"]
        fn sync_export_image(&self) -> bool;

        #[qinvokable]
        #[cxx_name = "setCaptureImage"]
        fn set_capture_image(self: Pin<&mut Self>, path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "setCaptureImageFromVariant"]
        fn set_capture_image_variant(self: Pin<&mut Self>, image: &QVariant) -> bool;

        #[qinvokable]
        #[cxx_name = "editExistingImage"]
        fn edit_existing_image(self: Pin<&mut Self>, path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "editExistingUrl"]
        fn edit_existing_url(self: Pin<&mut Self>) -> QString;

        #[qinvokable]
        #[cxx_name = "cropAnnotationCanvas"]
        fn crop_annotation_canvas(
            self: Pin<&mut Self>,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "handleSelectionAccepted"]
        fn handle_selection_accepted(
            self: Pin<&mut Self>,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
            actions: i32,
        );

        #[qinvokable]
        #[cxx_name = "ocrSetConfigSyncSuspended"]
        fn ocr_set_config_sync_suspended(self: Pin<&mut Self>, suspended: bool);

        #[qinvokable]
        #[cxx_name = "ocrConfigSyncSuspended"]
        fn ocr_config_sync_suspended(self: Pin<&mut Self>) -> bool;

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
        #[cxx_name = "startRecordingWithOutput"]
        fn start_recording_with_output(
            self: Pin<&mut Self>,
            mode: i32,
            withPointer: bool,
            outputUrl: &QString,
        );

        #[qinvokable]
        #[cxx_name = "beginRecordingRegion"]
        fn begin_recording_region(self: Pin<&mut Self>);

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

#[derive(Debug, Clone)]
struct PendingRegionRecording {
    mode_bits: i32,
    with_pointer: bool,
    settings: RecordingSettings,
    output_url: Option<String>,
}

#[allow(non_snake_case)]
pub struct VideoPlatformRust {
    pub isRecording: bool,
    pub supportedRecordingModes: i32,
    pub supportedFormats: i32,
    pub recordingState: i32,
    pub recordedTime: i64,
    runtime: RecordingRuntime,
    pending_region: Option<PendingRegionRecording>,
    locker_active: bool,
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
            pending_region: None,
            locker_active: false,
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
        let empty = QString::from("");
        self.as_mut()
            .start_recording_with_output(mode, with_pointer, &empty);
    }

    pub fn start_recording_with_output(
        mut self: Pin<&mut Self>,
        mode: i32,
        with_pointer: bool,
        output_url: &QString,
    ) {
        let owner = video_platform_owner(self.as_mut());
        let output = String::from(output_url);
        let output_opt = if output.trim().is_empty() {
            None
        } else {
            Some(output)
        };
        let settings = crate::config::load_settings();
        let recording_settings = RecordingSettings {
            format: settings.video_save.preferred_video_format,
            record_system_audio: settings.gui.video_record_system_audio,
            record_microphone: settings.gui.video_record_microphone,
        };
        // REC-32: X11/Null falha com a mensagem do VideoPlatformNull antes de
        // tocar no backend/recorder (o modo fake continua disponível p/ probes).
        let platform = recording::platform_name();
        if !self.as_ref().rust().runtime.is_fake()
            && let Some(message) = recording::platform_recording_message(&platform)
        {
            let events = [RecordEvent::RecordingFailed(message.to_string())];
            self.as_mut().apply_recording_events(owner, &events);
            return;
        }
        let region_mode = spectacle_record::recording_mode_for_bit(mode as u8)
            == Some(spectacle_record::RecordingMode::Region);
        let (events, starting) = {
            let mut rust = self.as_mut().rust_mut();
            rust.pending_region = region_mode.then(|| PendingRegionRecording {
                mode_bits: mode,
                with_pointer,
                settings: recording_settings,
                output_url: output_opt.clone(),
            });
            let events = rust.runtime.start(
                mode,
                with_pointer,
                recording_settings,
                output_opt.as_deref(),
                None,
            );
            (events, rust.runtime.is_starting())
        };
        self.as_mut().apply_recording_events(owner, &events);
        if starting {
            recording::timer_start(owner, 50);
        }
    }

    pub fn start_region_recording(
        mut self: Pin<&mut Self>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let owner = video_platform_owner(self.as_mut());
        let pending = self.as_mut().rust_mut().pending_region.take();
        let settings = pending.as_ref().map(|p| p.settings).unwrap_or_else(|| {
            let settings = crate::config::load_settings();
            RecordingSettings {
                format: settings.video_save.preferred_video_format,
                record_system_audio: settings.gui.video_record_system_audio,
                record_microphone: settings.gui.video_record_microphone,
            }
        });
        let mode_bits = pending
            .as_ref()
            .map(|p| p.mode_bits)
            .unwrap_or(spectacle_record::RecordingMode::Region as i32);
        let with_pointer = pending.as_ref().is_some_and(|p| p.with_pointer);
        let output_url = pending.and_then(|p| p.output_url);
        let (events, starting) = {
            let mut rust = self.as_mut().rust_mut();
            let events = rust.runtime.start(
                mode_bits,
                with_pointer,
                settings,
                output_url.as_deref(),
                Some((x, y, width, height)),
            );
            (events, rust.runtime.is_starting())
        };
        self.as_mut().apply_recording_events(owner, &events);
        if starting {
            recording::timer_start(owner, 50);
        }
    }

    pub fn finish_recording(mut self: Pin<&mut Self>) {
        let owner = video_platform_owner(self.as_mut());
        let events = {
            let mut rust = self.as_mut().rust_mut();
            rust.runtime.finish()
        };
        self.as_mut().apply_recording_events(owner, &events);
        let now = now_ms();
        let (tick_events, pending) = {
            let mut rust = self.as_mut().rust_mut();
            let events = rust.runtime.tick(now);
            let state = rust.runtime.state_id();
            (
                events,
                rust.runtime.is_starting()
                    || matches!(
                        state,
                        spectacle_record::RecordingState::Recording
                            | spectacle_record::RecordingState::Rendering
                    ),
            )
        };
        self.as_mut().apply_recording_events(owner, &tick_events);
        // Acelera Rendering/Finished do recorder ao encerrar a gravação.
        if pending {
            recording::timer_start(owner, 50);
        }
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
        let release_locker = {
            let mut rust = self.as_mut().rust_mut();
            let held = rust.locker_active;
            rust.locker_active = false;
            rust.pending_region = None;
            held
        };
        if release_locker {
            recording::locker_set(false);
        }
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
        let mut locker_change: Option<bool> = None;
        for event in events {
            match event {
                RecordEvent::RegionRequested => {
                    eprintln!("RECORDING_EVENT region requested");
                    qobject::core_begin_recording_region();
                }
                RecordEvent::MinimizeWindows {
                    rect,
                    caption,
                    desktop_file,
                    is_spectacle_target,
                } => {
                    if *is_spectacle_target {
                        eprintln!(
                            "RECORDING_EVENT minimize skipped target=spectacle caption={:?} desktop={:?}",
                            caption, desktop_file
                        );
                    } else {
                        let count = recording::minimize_intersecting(
                            rect.x,
                            rect.y,
                            rect.width,
                            rect.height,
                        );
                        eprintln!(
                            "RECORDING_EVENT minimize rect={},{} {}x{} count={} caption={:?} desktop={:?}",
                            rect.x, rect.y, rect.width, rect.height, count, caption, desktop_file
                        );
                    }
                }
                RecordEvent::RecordingCanceled(message) => {
                    eprintln!("RECORDING_EVENT canceled: {message}");
                    crate::capture_flow::request_recording_finished();
                    locker_change = Some(false);
                    new_state = Some(0);
                }
                RecordEvent::RecordingFailed(message) => {
                    crate::capture_flow::request_recording_finished();
                    locker_change = Some(false);
                    eprintln!("RECORDING_EVENT failed: {message}");
                    let translated = crate::i18n::tr_any(message);
                    let text = QString::from(translated.as_str());
                    let start_mode = qobject::export_manager_start_mode();
                    if start_mode == 0 {
                        qobject::inline_message_push_text(&text, 2, 0);
                    }
                    qobject::report_core_error(&text, start_mode);
                    new_state = Some(0);
                }
                RecordEvent::RecordingSaved(path) => {
                    crate::capture_flow::request_recording_finished();
                    locker_change = Some(false);
                    let temp_text = path.to_string_lossy().into_owned();
                    let temp_q = QString::from(temp_text.as_str());
                    let mode_label = match self.as_ref().rust().runtime.mode() {
                        Some(mode) => {
                            let raw = spectacle_record::recording_mode_label(mode);
                            crate::i18n::tr("@item recording mode", raw)
                        }
                        None => crate::i18n::tr("@item recording mode", "Full Screen"),
                    };
                    let label_q = QString::from(mode_label.as_str());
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
                    if *state == SessionState::Recording {
                        locker_change = Some(true);
                    }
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
        if let Some(active) = locker_change {
            let changed = {
                let mut rust = self.as_mut().rust_mut();
                if active {
                    if rust.locker_active {
                        false
                    } else {
                        rust.locker_active = true;
                        true
                    }
                } else if rust.locker_active {
                    rust.locker_active = false;
                    true
                } else {
                    false
                }
            };
            if changed {
                recording::locker_set(active);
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
                    let subtitle = crate::i18n::tr(
                        "@info:tooltip subtitle for recording tray icon",
                        "Time recorded: %1\nClick to finish recording",
                    )
                    .replace("%1", &format_duration(current_time));
                    recording::tray_update(owner, 1, with_audio, &subtitle);
                }
                2 => {
                    if state_changed {
                        recording::notify_save_in_progress();
                    }
                    let subtitle = crate::i18n::tr(
                        "@info:tooltip subtitle for rendering tray icon",
                        "Time recorded: %1\nClick to stop rendering early (this will lose data)",
                    )
                    .replace("%1", &format_duration(current_time));
                    recording::tray_update(owner, 2, with_audio, &subtitle);
                }
                _ => {
                    if previous_state != 0 || state == 0 {
                        recording::timer_stop(owner);
                        recording::tray_update(owner, 0, false, "");
                    }
                    qobject::close_recording_overlays();
                }
            }
        } else if let Some(ms) = new_time
            && *self.recordingState() == 1
        {
            let with_audio = self.as_ref().rust().runtime.is_recording_audio();
            let subtitle = crate::i18n::tr(
                "@info:tooltip subtitle for recording tray icon",
                "Time recorded: %1\nClick to finish recording",
            )
            .replace("%1", &format_duration(ms));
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
    ocr: OcrCoordinator,
    ocr_names: BTreeMap<String, String>,
    ocr_configured_at_init: Vec<String>,
    ocr_notification_pending: i32,
    ocr_export_in_progress: bool,
    quit_after_ocr: bool,
    capture_session_active: bool,
    recording_region_active: bool,
    edit_existing_url: QString,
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
            ocr: OcrCoordinator::new(),
            ocr_names: BTreeMap::new(),
            ocr_configured_at_init: Vec::new(),
            ocr_notification_pending: 0,
            ocr_export_in_progress: false,
            quit_after_ocr: false,
            capture_session_active: false,
            recording_region_active: false,
            edit_existing_url: QString::from(""),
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

        let configured = crate::config::load_settings().general.ocr_languages;
        let configured_q = strings_to_qstringlist(&configured);
        self.as_mut().rust_mut().ocr_configured_at_init = configured;
        qobject::ocr_init(&configured_q);
    }
}

fn format_duration(milliseconds: i64) -> String {
    spectacle_record::format_duration(milliseconds)
}

fn strings_to_qstringlist(values: &[String]) -> QStringList {
    let qstrings: Vec<QString> = values
        .iter()
        .map(|value| QString::from(value.as_str()))
        .collect();
    qstrings.iter().collect()
}

fn qstringlist_to_strings(values: &QStringList) -> Vec<String> {
    values.iter().map(String::from).collect()
}

fn push_ocr_inline(spec: InlineMessageSpec) {
    let translated = crate::i18n::tr_any(spec.text);
    let text = QString::from(translated.as_str());
    qobject::inline_message_push_spec(
        &text,
        spec.item_type,
        spec.subtype,
        spec.controls,
        spec.behaviors,
    );
}

fn compute_ocr_language_names(codes: &[String]) -> BTreeMap<String, String> {
    let mut names = BTreeMap::new();
    for code in codes {
        let display = spectacle_ocr::language_display_name(
            code,
            |iso| {
                let q = QString::from(iso);
                let value = String::from(&qobject::locale_native_language_name(&q));
                (!value.is_empty()).then_some(value)
            },
            |iso| {
                let q = QString::from(iso);
                let value = String::from(&qobject::locale_language_name(&q));
                (!value.is_empty()).then_some(value)
            },
        );
        names.insert(code.clone(), display);
    }
    names
}

fn persist_ocr_languages(languages: &[String]) {
    crate::config::with_store(|store| {
        if store.settings().general.ocr_languages != languages {
            store.settings_mut().general.ocr_languages = languages.to_vec();
            let _ = store.save();
        }
    });
}

fn core_owner(mut obj: Pin<&mut qobject::SpectacleCore>) -> usize {
    let pinned: Pin<&mut cxx_qt::QObject> = obj.as_mut().upcast_pin();
    let object: &cxx_qt::QObject = &pinned;
    object as *const cxx_qt::QObject as usize
}

fn sync_ocr_props(mut core: Pin<&mut qobject::SpectacleCore>) {
    let (available, status) = {
        let this = core.as_ref();
        let rust = this.rust();
        (rust.ocr.is_available(), rust.ocr.status().as_i32())
    };
    let mut available_changed = false;
    let mut status_changed = false;
    {
        let mut rust = core.as_mut().rust_mut();
        if rust.ocrAvailable != available {
            rust.ocrAvailable = available;
            available_changed = true;
        }
        if rust.ocrStatus != status {
            rust.ocrStatus = status;
            status_changed = true;
        }
    }
    if available_changed {
        core.as_mut().ocrAvailable_changed();
    }
    if status_changed {
        core.as_mut().ocrStatus_changed();
    }
}

impl qobject::SpectacleCore {
    pub fn start_ocr_extraction(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().start_ocr_flow(None)
    }

    pub fn start_ocr_extraction_with_language(
        mut self: Pin<&mut Self>,
        language_code: &QString,
    ) -> bool {
        let code = String::from(language_code);
        let code = if code.is_empty() { None } else { Some(code) };
        self.as_mut().start_ocr_flow(code)
    }

    fn start_ocr_flow(mut self: Pin<&mut Self>, language_code: Option<String>) -> bool {
        if *self.videoMode() {
            return false;
        }
        if qobject::capture_windows_count() > 0 {
            self.as_mut().rust_mut().ocr_export_in_progress = true;
            // Like upstream: accepts the current selection (emitting accepted
            // synchronously) and then runs OCR on the cropped/exported image.
            let accepted = qobject::selection_editor_accept(0);
            if !accepted {
                self.as_mut().rust_mut().ocr_export_in_progress = false;
            }
        }
        self.as_mut().perform_ocr_extraction(language_code)
    }

    fn perform_ocr_extraction(mut self: Pin<&mut Self>, language_code: Option<String>) -> bool {
        if *self.videoMode() {
            return false;
        }
        // Upstream performOcrExtraction() calls syncExportImage() before
        // reading ExportManager::image() (OCR-28).
        qobject::annotation_sync_now();
        if !self.as_ref().rust().ocr.is_available() {
            push_ocr_inline(spectacle_ocr::inline_not_available());
            return false;
        }
        let image_valid = qobject::export_manager_image_valid();
        if !image_valid {
            push_ocr_inline(spectacle_ocr::inline_no_screenshot());
            return false;
        }
        push_ocr_inline(spectacle_ocr::inline_extracting());
        let request = {
            let mut rust = self.as_mut().rust_mut();
            rust.ocr
                .request_recognition(image_valid, language_code.as_deref())
        };
        match request {
            RecognitionRequest::Accepted(start) => {
                sync_ocr_props(self.as_mut());
                let image = qobject::export_manager_current_image();
                let languages = strings_to_qstringlist(&start.languages);
                qobject::ocr_process_image(&image, &languages);
                true
            }
            RecognitionRequest::Rejected(_) => {
                sync_ocr_props(self.as_mut());
                self.as_mut().handle_ocr_signal(
                    RecognitionSignal {
                        text: String::new(),
                        languages: Vec::new(),
                        success: false,
                    },
                    false,
                );
                false
            }
        }
    }

    pub fn ocr_available_languages(self: Pin<&mut Self>) -> QVariant {
        let this = self.as_ref();
        let rust = this.rust();
        if !rust.ocr.is_available() || rust.ocr_names.is_empty() {
            return QVariant::default();
        }
        let codes: Vec<String> = rust.ocr_names.keys().cloned().collect();
        let names: Vec<String> = rust.ocr_names.values().cloned().collect();
        let codes_q = strings_to_qstringlist(&codes);
        let names_q = strings_to_qstringlist(&names);
        qobject::ocr_language_map(&codes_q, &names_q)
    }

    pub fn ocr_current_language_code(self: Pin<&mut Self>) -> QString {
        let this = self.as_ref();
        let code = this.rust().ocr.current_language_code();
        QString::from(code.as_str())
    }

    pub fn set_fake_ocr(
        self: Pin<&mut Self>,
        enabled: bool,
        text: &QString,
        success: bool,
        delay_ms: i32,
    ) {
        qobject::ocr_set_fake(enabled, text, success, delay_ms);
    }

    pub fn ocr_init_finished(
        mut self: Pin<&mut Self>,
        success: bool,
        available: &QStringList,
        active: &QStringList,
    ) {
        let available_vec = qstringlist_to_strings(available);
        let worker_active = qstringlist_to_strings(active);
        let configured = self.as_ref().rust().ocr_configured_at_init.clone();
        let outcome: InitOutcome = {
            let mut rust = self.as_mut().rust_mut();
            let outcome = rust.ocr.initialize(&configured, &available_vec, success);
            if outcome.success {
                rust.ocr_names = compute_ocr_language_names(&outcome.available_languages);
            } else {
                rust.ocr_names.clear();
            }
            outcome
        };
        if let Some(languages) = outcome.persist_languages.clone() {
            persist_ocr_languages(&languages);
        }
        sync_ocr_props(self.as_mut());
        eprintln!(
            "OCR_EVENT init success={} available={:?} active={:?} workerActive={:?}",
            outcome.success, outcome.available_languages, outcome.active_languages, worker_active
        );
    }

    pub fn ocr_languages_changed(mut self: Pin<&mut Self>, active: &QStringList, success: bool) {
        let active_vec = qstringlist_to_strings(active);
        let persist = self
            .as_mut()
            .rust_mut()
            .ocr
            .languages_changed(&active_vec, success);
        if let Some(languages) = persist {
            persist_ocr_languages(&languages);
        }
        sync_ocr_props(self.as_mut());
    }

    pub fn ocr_image_processed(
        mut self: Pin<&mut Self>,
        text: &QString,
        active: &QStringList,
        success: bool,
    ) {
        let text_string = String::from(text);
        let active_vec = qstringlist_to_strings(active);
        let outcome: CompletionOutcome = {
            let mut rust = self.as_mut().rust_mut();
            rust.ocr
                .complete_recognition(&text_string, &active_vec, success)
        };
        sync_ocr_props(self.as_mut());
        self.as_mut()
            .handle_ocr_signal(outcome.signal, outcome.copy_text);
        if let Some(restore) = outcome.restore_languages {
            let restore_q = strings_to_qstringlist(&restore);
            qobject::ocr_set_languages(&restore_q);
        }
    }

    pub fn ocr_timeout(mut self: Pin<&mut Self>) {
        let signal = { self.as_mut().rust_mut().ocr.timeout() };
        sync_ocr_props(self.as_mut());
        self.as_mut().handle_ocr_signal(signal, false);
    }

    pub fn ocr_notification_expired(mut self: Pin<&mut Self>) {
        let remaining = {
            let mut rust = self.as_mut().rust_mut();
            rust.ocr_notification_pending = (rust.ocr_notification_pending - 1).max(0);
            rust.ocr_notification_pending
        };
        if remaining == 0 {
            let owner = core_owner(self.as_mut());
            qobject::core_schedule_call(owner, 250, &QString::from("ocrNotificationRelease"));
        }
    }

    pub fn ocr_notification_release(self: Pin<&mut Self>) {
        if self.as_ref().rust().ocr_notification_pending <= 0 {
            qobject::core_release_event_loop();
        }
    }

    pub fn sync_export_image(&self) -> bool {
        qobject::annotation_sync_now()
    }

    pub fn set_capture_image(mut self: Pin<&mut Self>, path: &QString) -> bool {
        if !qobject::annotation_new_capture_from_file(path) {
            return false;
        }
        qobject::export_manager_update_timestamp();
        qobject::inline_message_clear();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.videoMode = false;
            rust.currentVideo = QUrl::default();
            rust.edit_existing_url = QString::from("");
            rust.capture_session_active = true;
        }
        self.as_mut().videoMode_changed();
        self.as_mut().currentVideo_changed();
        let no_name = QString::from("");
        qobject::set_viewer_title(2, &no_name); // Unsaved*
        true
    }

    pub fn set_capture_image_variant(mut self: Pin<&mut Self>, image: &QVariant) -> bool {
        if !qobject::annotation_new_capture_from_image(image) {
            return false;
        }
        qobject::export_manager_update_timestamp();
        qobject::inline_message_clear();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.videoMode = false;
            rust.currentVideo = QUrl::default();
            rust.edit_existing_url = QString::from("");
            rust.capture_session_active = true;
        }
        self.as_mut().videoMode_changed();
        self.as_mut().currentVideo_changed();
        let no_name = QString::from("");
        qobject::set_viewer_title(2, &no_name); // Unsaved*
        true
    }

    pub fn edit_existing_image(mut self: Pin<&mut Self>, path: &QString) -> bool {
        let raw = String::from(path);
        let local_path = if raw.starts_with("file:") {
            spectacle_config::settings::file_url_to_path(&raw)
                .to_string_lossy()
                .into_owned()
        } else {
            raw.clone()
        };
        if local_path.is_empty() || !std::path::Path::new(&local_path).is_file() {
            return false;
        }
        let qpath = QString::from(local_path.as_str());
        if !qobject::annotation_new_capture_from_file(&qpath) {
            return false;
        }
        qobject::export_manager_update_timestamp();
        qobject::inline_message_clear();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.videoMode = false;
            rust.currentVideo = QUrl::default();
            rust.edit_existing_url = qpath.clone();
            rust.capture_session_active = true;
        }
        self.as_mut().videoMode_changed();
        self.as_mut().currentVideo_changed();
        qobject::show_ocr_viewer();
        qobject::set_viewer_annotating(true);
        let file_name = std::path::Path::new(&local_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = QString::from(file_name.as_str());
        qobject::set_viewer_title(3, &title);
        eprintln!(
            "CAPTURE_EVENT editExisting path={} title={}",
            local_path, file_name
        );
        true
    }

    pub fn edit_existing_url(mut self: Pin<&mut Self>) -> QString {
        self.as_mut().rust().edit_existing_url.clone()
    }

    pub fn crop_annotation_canvas(
        self: Pin<&mut Self>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> bool {
        qobject::annotation_crop_canvas(x, y, width, height)
    }

    pub fn handle_selection_accepted(
        mut self: Pin<&mut Self>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        actions: i32,
    ) {
        let ocr_in_progress = self.as_ref().rust().ocr_export_in_progress;
        if ocr_in_progress {
            self.as_mut().rust_mut().ocr_export_in_progress = false;
            self.as_mut().rust_mut().capture_session_active = false;
            let close_after_ocr = crate::config::load_settings().general.close_after_ocr;
            qobject::close_capture_windows();
            qobject::annotation_crop_canvas(x, y, width, height);
            let base_actions = if (actions & ExportAction::ANY_ACTION.bits() as i32) != 0 {
                actions
            } else {
                qobject::export_manager_auto_export_actions()
            };
            let adjusted = spectacle_export::adjust_actions_for_ocr_export(
                ExportAction::from_bits((base_actions & 0xFF) as u8),
                close_after_ocr,
            );
            qobject::show_ocr_viewer();
            qobject::set_viewer_annotating(false);
            let url = self.as_ref().rust().edit_existing_url.clone();
            if adjusted.bits() != 0 {
                let _ = qobject::export_manager_export_actions(adjusted.bits() as i32, &url);
            }
            if close_after_ocr {
                self.as_mut().rust_mut().quit_after_ocr = true;
            }
            eprintln!(
                "OCR_EVENT accepted rect={},{} {}x{} actions={} adjusted={} closeAfterOcr={}",
                x,
                y,
                width,
                height,
                base_actions,
                adjusted.bits(),
                close_after_ocr
            );
            return;
        }
        // REC-05: overlay em modo vídeo (Region sem rect) devolve o rect;
        // inicia a gravação de região com o output pendente.
        if self.as_ref().rust().recording_region_active {
            self.as_mut().rust_mut().recording_region_active = false;
            qobject::prepare_recording_overlays();
            let pointer = self.as_ref().rust().videoPlatform;
            if !pointer.is_null() {
                let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
                video_platform.start_region_recording(x, y, width, height);
            }
            eprintln!(
                "CAPTURE_EVENT accepted video recording region rect={},{} {}x{} actions={}",
                x, y, width, height, actions
            );
            return;
        }
        // Aceite de seleção fora do OCR (modo imagem): somente quando há uma
        // sessão de captura ativa (setCaptureImage/editExistingImage/captura
        // real). Em probes de overlay sem captura o sinal accepted é observado
        // sem efeitos colaterais de exportação.
        if !self.as_ref().rust().capture_session_active {
            return;
        }
        self.as_mut().rust_mut().capture_session_active = false;
        if self.as_ref().rust().videoMode {
            eprintln!(
                "CAPTURE_EVENT accepted video region rect={},{} {}x{} actions={}",
                x, y, width, height, actions
            );
            return;
        }
        let settings = crate::config::load_settings();
        qobject::close_capture_windows();
        let cropped = qobject::annotation_crop_canvas(x, y, width, height);
        let base_actions = if (actions & ExportAction::ANY_ACTION.bits() as i32) != 0 {
            actions
        } else {
            qobject::export_manager_auto_export_actions()
        };
        let export_actions = ExportAction::from_bits((base_actions & 0xFF) as u8);
        let will_quit = spectacle_export::should_quit_after_export(
            export_actions,
            settings.gui.quit_after_save_copy_export,
        );
        if !will_quit {
            qobject::show_ocr_viewer();
            qobject::set_viewer_annotating(false);
            let no_name = QString::from("");
            qobject::set_viewer_title(2, &no_name);
        }
        let url = self.as_ref().rust().edit_existing_url.clone();
        if export_actions.bits() != 0 {
            let _ = qobject::export_manager_export_actions(export_actions.bits() as i32, &url);
        }
        eprintln!(
            "CAPTURE_EVENT accepted rect={},{} {}x{} cropped={} actions={} willQuit={}",
            x,
            y,
            width,
            height,
            cropped,
            export_actions.bits(),
            will_quit
        );
    }

    pub fn ocr_set_config_sync_suspended(mut self: Pin<&mut Self>, suspended: bool) {
        let settings_languages = crate::config::load_settings().general.ocr_languages;
        let apply = {
            let mut rust = self.as_mut().rust_mut();
            rust.ocr
                .set_config_sync_suspended(suspended, &settings_languages)
        };
        if let Some(languages) = apply {
            let languages_q = strings_to_qstringlist(&languages);
            qobject::ocr_set_languages(&languages_q);
        }
        eprintln!("OCR_EVENT configSyncSuspended={}", suspended);
    }

    pub fn ocr_config_sync_suspended(self: Pin<&mut Self>) -> bool {
        let this = self.as_ref();
        this.rust().ocr.is_config_sync_suspended()
    }

    fn handle_ocr_signal(mut self: Pin<&mut Self>, signal: RecognitionSignal, copy_text: bool) {
        push_ocr_inline(spectacle_ocr::inline_for_recognition(&signal));
        if copy_text && !signal.text.is_empty() {
            let text_q = QString::from(signal.text.as_str());
            qobject::core_clipboard_set_text(&text_q);
        }
        let notification = {
            let this = self.as_ref();
            let rust = this.rust();
            spectacle_ocr::notification_for(&signal, &rust.ocr_names)
        };
        if let Some(notification) = notification {
            let text_q = QString::from(signal.text.as_str());
            let translated_body = crate::i18n::tr_any(notification.text.as_str());
            let body_q = QString::from(translated_body.as_str());
            qobject::ocr_notify_text_extracted(&text_q, &body_q);
            let timeout = std::env::var("SPECTACLE_QT_OCR_NOTIFICATION_TIMEOUT_MS")
                .ok()
                .and_then(|value| value.parse::<i32>().ok())
                .filter(|value| *value > 0)
                .unwrap_or(spectacle_ocr::OCR_NOTIFICATION_TIMEOUT_MS);
            let owner = core_owner(self.as_mut());
            self.as_mut().rust_mut().ocr_notification_pending += 1;
            qobject::core_schedule_call(owner, timeout, &QString::from("ocrNotificationExpired"));
            let quit_after_ocr = {
                let mut rust = self.as_mut().rust_mut();
                let quit = rust.quit_after_ocr;
                if quit {
                    rust.quit_after_ocr = false;
                }
                quit
            };
            if quit_after_ocr {
                qobject::close_capture_windows();
                eprintln!("OCR_EVENT quitAfterOcr closing windows");
            }
        }
    }

    pub fn cancel_screenshot(&self) {
        crate::capture_flow::request_cancel();
        eprintln!("SPECTACLE_CAPTURE_CANCEL requested=1");
    }
    pub fn take_new_screenshot(&self) {
        let mode =
            crate::config::capture_mode_to_i32(crate::config::load_settings().gui.capture_mode);
        crate::capture_flow::request_capture(mode);
        eprintln!("SPECTACLE_CAPTURE_REQUEST mode={mode}");
    }
    pub fn start_recording(self: Pin<&mut Self>, mode: i32, with_pointer: bool) {
        let pointer = self.as_ref().rust().videoPlatform;
        if !pointer.is_null() {
            let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
            video_platform.start_recording(mode, with_pointer);
        }
    }
    pub fn start_recording_with_output(
        self: Pin<&mut Self>,
        mode: i32,
        with_pointer: bool,
        output_url: &QString,
    ) {
        let pointer = self.as_ref().rust().videoPlatform;
        if !pointer.is_null() {
            let video_platform = unsafe { Pin::new_unchecked(&mut *pointer) };
            video_platform.start_recording_with_output(mode, with_pointer, output_url);
        }
    }
    pub fn begin_recording_region(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            rust.recording_region_active = true;
            rust.videoMode = true;
        }
        self.as_mut().videoMode_changed();
        qobject::show_recording_overlays();
        eprintln!("RECORDING_EVENT region overlay");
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
