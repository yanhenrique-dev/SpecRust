//! F8.3: captura de imagem para o AppCommand::Capture (KWin ScreenShot3/2 e
//! fallback determinístico `SPECTACLE_CAPTURE_FAKE=1` para probes offscreen).
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use spectacle_capture::{CaptureBackend, CaptureOptions, InteractiveKind};
use spectacle_capture_kwin::KWinBackend;

fn pending_captures() -> &'static Mutex<VecDeque<i32>> {
    static PENDING: OnceLock<Mutex<VecDeque<i32>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// Fila de pedidos de captura vindos do QML/Core (ex.: botão do DialogPage ou
/// ScreenshotModeMenu). O loop do binário `spectacle` drena e executa.
pub fn request_capture(mode: i32) {
    if let Ok(mut queue) = pending_captures().lock() {
        queue.push_back(mode);
    }
}

pub fn take_pending_capture() -> Option<i32> {
    pending_captures()
        .lock()
        .ok()
        .and_then(|mut queue| queue.pop_front())
}

static CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);

/// UID-08: `SpectacleCore.cancelScreenshot()` sinaliza o loop principal para
/// cancelar a captura atrasada pendente (botão "Cancel (N seconds)").
pub fn request_cancel() {
    CANCEL_REQUESTED.store(true, Ordering::SeqCst);
}

pub fn take_cancel_request() -> bool {
    CANCEL_REQUESTED.swap(false, Ordering::SeqCst)
}

static RECORDING_FINISHED: AtomicBool = AtomicBool::new(false);

/// REC-38: o core sinaliza que a gravação terminou (salva, cancelada ou
/// falhou) para o loop principal liberar o keepalive do AppActor.
pub fn request_recording_finished() {
    RECORDING_FINISHED.store(true, Ordering::SeqCst);
}

pub fn take_recording_finished() -> bool {
    RECORDING_FINISHED.swap(false, Ordering::SeqCst)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureFrame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub title: String,
    pub backend: &'static str,
}

pub fn fake_frame(width: u32, height: u32, seed: u8) -> CaptureFrame {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            rgba.push(((x + seed as u32) % 256) as u8);
            rgba.push(((y + seed as u32 * 2) % 256) as u8);
            rgba.push(((x / 2 + y / 2 + seed as u32) % 256) as u8);
            rgba.push(255);
        }
    }
    CaptureFrame {
        rgba,
        width,
        height,
        scale: 1.0,
        title: "Spectacle".to_string(),
        backend: "fake",
    }
}

pub fn capture(
    grab_mode: i32,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
) -> Result<CaptureFrame, String> {
    if std::env::var_os("SPECTACLE_CAPTURE_FAKE").is_some() {
        return Ok(fake_frame(320, 200, 7));
    }
    let backend = KWinBackend::connect().map_err(|error| error.to_string())?;
    let options = CaptureOptions {
        include_cursor: include_pointer,
        include_decorations,
        include_shadow,
        native_size: true,
    };
    let image = match grab_mode {
        1 | 32 => backend
            .capture_workspace(&options)
            .map_err(|error| error.to_string())?,
        2 => backend
            .capture_active_screen(&options)
            .map_err(|error| error.to_string())?,
        4 => backend
            .capture_active_window(&options)
            .map_err(|error| error.to_string())?,
        8 | 16 => backend
            .capture_interactive(InteractiveKind::Window, &options)
            .map_err(|error| error.to_string())?,
        64 => backend
            .capture_workspace(&options)
            .map_err(|error| error.to_string())?,
        other => return Err(format!("unsupported grab mode {other}")),
    };
    let rgba = image.to_rgba8().map_err(|error| error.to_string())?;
    Ok(CaptureFrame {
        rgba,
        width: image.width,
        height: image.height,
        scale: image.scale,
        title: image.caption.unwrap_or_else(|| "Spectacle".to_string()),
        backend: "kwin",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_finished_request_is_consumed_once() {
        let _ = take_recording_finished();
        assert!(!take_recording_finished());
        request_recording_finished();
        assert!(take_recording_finished());
        assert!(!take_recording_finished());
    }

    #[test]
    fn cancel_request_is_consumed_once() {
        let _ = take_cancel_request();
        assert!(!take_cancel_request());
        request_cancel();
        assert!(take_cancel_request());
        assert!(!take_cancel_request());
    }

    #[test]
    fn fake_frame_has_expected_rgba_layout() {
        let frame = fake_frame(4, 3, 1);
        assert_eq!(frame.width, 4);
        assert_eq!(frame.height, 3);
        assert_eq!(frame.rgba.len(), 4 * 3 * 4);
        assert_eq!(&frame.rgba[0..4], &[1, 2, 1, 255]);
        assert_eq!(frame.backend, "fake");
    }

    #[test]
    fn pending_capture_queue_roundtrip() {
        while take_pending_capture().is_some() {}
        request_capture(4);
        request_capture(1);
        assert_eq!(take_pending_capture(), Some(4));
        assert_eq!(take_pending_capture(), Some(1));
        assert_eq!(take_pending_capture(), None);
    }
}
