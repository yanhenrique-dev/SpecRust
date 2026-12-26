//! Headless/runtime probe for the KWin recording backend:
//! - real `WaylandScreencast::connect()` path (Wayland display / global check);
//! - real `KWinWindowInfoClient::query_window_info()` path over the session bus.
//!
//! It prints deterministic lines consumed by `fixtures/spikes/spectacle-record-kwin-probe.log`.
//! Unit tests cover parsing/selection, output helpers and the recording controller
//! (start queue, stream lifecycle and recorder state mapping).

use spectacle_record::RecordingMode;
use spectacle_record_kwin::{
    KWinWindowInfoClient, RecordRequest, RecordingController, WaylandScreencast, query_selection,
};

fn main() {
    println!("RECORD_KWIN_PROBE start");
    match WaylandScreencast::connect() {
        Ok(screencast) => {
            println!(
                "WAYLAND_OK version={} outputs={}",
                screencast.protocol_version(),
                screencast.output_count()
            );
        }
        Err(error) => {
            println!("WAYLAND_UNAVAILABLE {error}");
        }
    }

    match KWinWindowInfoClient::connect() {
        Ok(client) => match query_selection(&client, RecordingMode::Screen, (0, 0), &[]) {
            Ok(selection) => println!("DBUS_QUERY_OK {selection:?}"),
            Err(error) => println!("DBUS_QUERY_ERROR {error}"),
        },
        Err(error) => println!("DBUS_CONNECT_ERROR {error}"),
    }

    // Exercise the controller type in the probe binary as a compile/link
    // sanity check for the generic orchestration API.
    let _ = std::mem::size_of::<
        RecordingController<WaylandScreencast, DummyRecorder, KWinWindowInfoClient>,
    >();
    let _ = std::mem::size_of::<RecordRequest>();
    let _ = std::mem::size_of::<Option<RecordingMode>>();
    println!("RECORD_KWIN_PROBE done");
}

struct DummyRecorder;

impl spectacle_record_kwin::Recorder for DummyRecorder {
    fn state(&self) -> spectacle_record_kwin::RecorderState {
        spectacle_record_kwin::RecorderState::Idle
    }
    fn suggested_encoders(&self) -> Vec<spectacle_record::Encoder> {
        Vec::new()
    }
    fn configure(
        &mut self,
        _config: &spectacle_record_kwin::RecorderConfig,
    ) -> Result<(), spectacle_record_kwin::RecordError> {
        Ok(())
    }
    fn start(&mut self) -> Result<(), spectacle_record_kwin::RecordError> {
        Ok(())
    }
    fn stop(&mut self) -> Result<(), spectacle_record_kwin::RecordError> {
        Ok(())
    }
    fn set_max_pending_frames(&mut self, _frames: u32) {}
    fn is_recording_audio(&self) -> bool {
        false
    }
}
