//! F8.3/F9.6: captura de imagem (KWin ScreenShot3/2, XCB e Null) com
//! composição multi-monitor, metadados e fallback `SPECTACLE_CAPTURE_FAKE=1`.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use spectacle_capture::composition::{ScreenCapture, SubGeometry, combine_images};
use spectacle_capture::orchestration::{GrabModeSet, ShutterModes, effective_capture_delay_ms};
use spectacle_capture::{
    CaptureBackend, CaptureError, CaptureOptions, CapturedImage, InteractiveKind,
};
use spectacle_capture_kwin::KWinBackend;
use spectacle_capture_xcb::XcbBackend;
use spectacle_cli::platform::{ImagePlatform, select_image_platform};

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

/// CAP-01/02: contexto de plataforma detectado a partir dos envs do processo
/// (QPA/XDG) + disponibilidade do KWin ScreenShot.
pub fn platform_environment() -> (bool, bool, String) {
    let qpa = std::env::var("QT_QPA_PLATFORM")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let xdg = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let qpa_wayland = qpa.contains("wayland");
    let qpa_x11 = qpa.contains("xcb") || qpa.contains("x11");
    let is_wayland = qpa_wayland
        || (qpa.is_empty()
            && (xdg.eq_ignore_ascii_case("wayland")
                || std::env::var_os("WAYLAND_DISPLAY").is_some()));
    let is_x11 = qpa_x11
        || (qpa.is_empty()
            && !is_wayland
            && (xdg.eq_ignore_ascii_case("x11") || std::env::var_os("DISPLAY").is_some()));
    (is_wayland, is_x11, xdg)
}

/// CAP-01: seleção pura (override `SPECTACLE_IMAGE_PLATFORM` → KWin → XCB se
/// X11 real → Null), espelhando PlatformLoader.cpp.
pub fn select_platform_for(
    env_override: Option<&str>,
    kwin_available: bool,
    is_wayland: bool,
    is_x11: bool,
    xdg_session_type: &str,
) -> ImagePlatform {
    let _ = is_wayland;
    select_image_platform(env_override, kwin_available, is_x11, xdg_session_type).platform
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePlatform {
    pub platform: ImagePlatform,
    pub is_wayland: bool,
    pub is_x11: bool,
    pub kwin_available: bool,
    /// Interface KWin exposta (ScreenShot3/ScreenShot2), quando disponível.
    pub kwin_backend: Option<&'static str>,
    pub warning: Option<String>,
}

pub fn detect_runtime_platform() -> RuntimePlatform {
    let (is_wayland, is_x11, xdg) = platform_environment();
    let env_override = std::env::var("SPECTACLE_IMAGE_PLATFORM").ok();
    let kwin_backend = KWinBackend::connect()
        .ok()
        .map(|backend| backend.version().as_str());
    let kwin_available = kwin_backend.is_some();
    let choice = select_image_platform(env_override.as_deref(), kwin_available, is_x11, &xdg);
    RuntimePlatform {
        platform: choice.platform,
        is_wayland,
        is_x11,
        kwin_available,
        kwin_backend,
        warning: choice.warning,
    }
}

/// CAP-26/27: modos anunciados pelo backend escolhido.
pub fn platform_modes_for(
    platform: ImagePlatform,
    screen_count: usize,
    xcb_monitors: Option<usize>,
) -> (GrabModeSet, ShutterModes) {
    match platform {
        ImagePlatform::KWin => (GrabModeSet::kwin(screen_count), ShutterModes::kwin()),
        ImagePlatform::Xcb => (
            GrabModeSet::xcb(xcb_monitors.unwrap_or(screen_count.max(1))),
            ShutterModes::xcb(),
        ),
        ImagePlatform::Null => (GrabModeSet::null(), ShutterModes::null()),
    }
}

/// CAP-13/32: geometria de QScreen para composição e metadados.
/// `raw_x/raw_y` são a posição de `QScreen::geometry()` (plataforma nativa);
/// `width/height` já são lógicos no Qt 6; `dpr` é o devicePixelRatio da tela.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub name: String,
    pub raw_x: f64,
    pub raw_y: f64,
    pub width: f64,
    pub height: f64,
    pub dpr: f64,
}

impl ScreenInfo {
    /// `Geometry::mapFromPlatformPoint` (divide por DPR apenas em X11).
    pub fn logical_xy(&self, is_x11: bool, scale: f64) -> (f64, f64) {
        map_from_platform_point(is_x11, self.raw_x, self.raw_y, scale)
    }

    pub fn logical_rect(&self, is_x11: bool) -> (f64, f64, f64, f64) {
        let (x, y) = self.logical_xy(is_x11, self.dpr);
        (x, y, self.width, self.height)
    }
}

pub fn map_from_platform_point(is_x11: bool, x: f64, y: f64, dpr: f64) -> (f64, f64) {
    if is_x11 && dpr > 0.0 && dpr.is_finite() {
        (x / dpr, y / dpr)
    } else {
        (x, y)
    }
}

pub fn parse_screen_entries(entries: &[String]) -> Vec<ScreenInfo> {
    entries
        .iter()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 6 {
                return None;
            }
            Some(ScreenInfo {
                name: parts[0].to_string(),
                raw_x: parts[1].parse().ok()?,
                raw_y: parts[2].parse().ok()?,
                width: parts[3].parse().ok()?,
                height: parts[4].parse().ok()?,
                dpr: parts[5].parse().ok()?,
            })
        })
        .collect()
}

pub fn runtime_screens() -> Vec<ScreenInfo> {
    parse_screen_entries(&crate::main_runtime::screen_entries())
}

pub fn platform_modes(runtime: &RuntimePlatform) -> (GrabModeSet, ShutterModes) {
    let screens = runtime_screens();
    let screen_count = screens.len().max(1);
    let xcb_monitors = if runtime.platform == ImagePlatform::Xcb {
        XcbBackend::connect().ok().map(|b| b.monitors().len())
    } else {
        None
    };
    platform_modes_for(runtime.platform, screen_count, xcb_monitors)
}

pub fn effective_capture_delay(requested_timeout_ms: i64) -> i64 {
    let runtime = detect_runtime_platform();
    effective_capture_delay_ms(
        requested_timeout_ms,
        runtime.platform == ImagePlatform::Xcb,
        false,
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureFrame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub title: String,
    pub backend: &'static str,
    pub logical_x: f64,
    pub logical_y: f64,
    pub screen: Option<String>,
    pub sub_geometries: Vec<SubGeometry>,
}

impl CaptureFrame {
    /// CAP-32: metadados de subgeometrias no formato aceito pela FFI C++.
    pub fn sub_geometries_string(&self) -> String {
        sub_geometries_string(&self.sub_geometries)
    }
}

pub fn sub_geometries_string(sub: &[SubGeometry]) -> String {
    sub.iter()
        .map(|g| format!("{},{},{},{},{}", g.x, g.y, g.width, g.height, g.dpr))
        .collect::<Vec<_>>()
        .join(";")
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
        logical_x: 0.0,
        logical_y: 0.0,
        screen: None,
        sub_geometries: Vec::new(),
    }
}

fn frame_from_image(
    image: CapturedImage,
    backend: &'static str,
) -> Result<CaptureFrame, CaptureError> {
    let rgba = image.to_rgba8()?;
    Ok(CaptureFrame {
        rgba,
        width: image.width,
        height: image.height,
        scale: image.scale,
        title: image.caption.unwrap_or_else(|| "Spectacle".to_string()),
        backend,
        logical_x: image.logical_x,
        logical_y: image.logical_y,
        screen: image.screen,
        sub_geometries: image.sub_geometries,
    })
}

/// CAP-13: aplica logicalXY a partir do `screen` dos metadados (ou da tela
/// alvo de CaptureScreen), usando a posição lógica da tela.
pub fn apply_screen_metadata(
    image: &mut CapturedImage,
    screens: &[ScreenInfo],
    is_x11: bool,
    target_screen: Option<&ScreenInfo>,
) {
    let matching = image
        .screen
        .as_deref()
        .and_then(|id| screens.iter().find(|s| s.name == id))
        .or(target_screen);
    if let Some(screen) = matching {
        let scale = if image.scale > 0.0 {
            image.scale
        } else {
            screen.dpr
        };
        let (x, y) = screen.logical_xy(is_x11, scale);
        image.logical_x = x;
        image.logical_y = y;
        if image.screen.is_none() {
            image.screen = Some(screen.name.clone());
        }
    }
}

/// CAP-14/15: composição multi-monitor (combinedImage) a partir de capturas
/// já com logicalXY/DPR preenchidos.
pub fn compose_screen_captures(captures: Vec<CapturedImage>) -> Result<CaptureFrame, CaptureError> {
    if captures.is_empty() {
        return Err(CaptureError::InvalidMetadata(
            "combinedImage sem imagens".into(),
        ));
    }
    if captures.len() == 1 {
        return frame_from_image(captures.into_iter().next().unwrap(), "kwin");
    }
    let screen_captures: Vec<ScreenCapture> = captures
        .iter()
        .map(|image| ScreenCapture {
            image: image.clone(),
            logical_x: image.logical_x,
            logical_y: image.logical_y,
            dpr: image.scale,
        })
        .collect();
    let composed = combine_images(&screen_captures)?;
    let rgba = composed.to_straight_rgba8();
    Ok(CaptureFrame {
        rgba,
        width: composed.width,
        height: composed.height,
        scale: composed.dpr,
        title: "Spectacle".to_string(),
        backend: "kwin",
        logical_x: composed.logical_x,
        logical_y: composed.logical_y,
        screen: None,
        sub_geometries: composed.sub_geometries,
    })
}

fn capture_kwin_frame(
    backend: &KWinBackend,
    grab_mode: i32,
    options: &CaptureOptions,
    screens: &[ScreenInfo],
    is_x11: bool,
) -> Result<CaptureFrame, CaptureError> {
    match grab_mode {
        1 | 32 | 64 => {
            if screens.is_empty() {
                let mut image = backend.capture_workspace(options)?;
                apply_screen_metadata(&mut image, screens, is_x11, None);
                return frame_from_image(image, "kwin");
            }
            let mut captures = Vec::new();
            let mut last_error = None;
            for screen in screens {
                match backend.capture_screen(&screen.name, options) {
                    Ok(mut image) => {
                        apply_screen_metadata(&mut image, screens, is_x11, Some(screen));
                        captures.push(image);
                    }
                    Err(CaptureError::Cancelled) => return Err(CaptureError::Cancelled),
                    Err(error) => last_error = Some(error),
                }
            }
            if captures.is_empty() {
                return Err(last_error.unwrap_or(CaptureError::CaptureFailed(
                    "KWin ScreenShot retornou nenhuma tela".into(),
                )));
            }
            compose_screen_captures(captures)
        }
        2 => {
            let mut image = backend.capture_active_screen(options)?;
            apply_screen_metadata(&mut image, screens, is_x11, None);
            frame_from_image(image, "kwin")
        }
        4 => {
            let mut image = backend.capture_active_window(options)?;
            apply_screen_metadata(&mut image, screens, is_x11, None);
            frame_from_image(image, "kwin")
        }
        8 | 16 => {
            let mut image = backend.capture_interactive(InteractiveKind::Window, options)?;
            apply_screen_metadata(&mut image, screens, is_x11, None);
            frame_from_image(image, "kwin")
        }
        other => Err(CaptureError::CaptureFailed(format!(
            "unsupported grab mode {other}"
        ))),
    }
}

fn capture_xcb_frame(
    grab_mode: i32,
    options: &CaptureOptions,
) -> Result<CaptureFrame, CaptureError> {
    let backend = XcbBackend::connect()?;
    let mut image = match grab_mode {
        1 | 32 | 64 => backend.capture_workspace(options)?,
        2 => backend.capture_active_screen(options)?,
        4 => backend.capture_active_window(options)?,
        8 => backend.capture_interactive(InteractiveKind::Window, options)?,
        16 => backend.capture_transient_with_parent(options)?,
        other => {
            return Err(CaptureError::CaptureFailed(format!(
                "unsupported grab mode {other}"
            )));
        }
    };
    let dpr = crate::main_runtime::device_pixel_ratio();
    if dpr > 0.0 && (dpr - 1.0).abs() > f64::EPSILON {
        image.scale = dpr;
    }
    frame_from_image(image, "xcb")
}

pub fn capture(
    grab_mode: i32,
    include_pointer: bool,
    include_decorations: bool,
    include_shadow: bool,
) -> Result<CaptureFrame, CaptureError> {
    if std::env::var_os("SPECTACLE_CAPTURE_FAKE").is_some() {
        if std::env::var_os("SPECTACLE_CAPTURE_FAKE_CANCEL").is_some() {
            return Err(CaptureError::Cancelled);
        }
        let mut frame = fake_frame(320, 200, 7);
        // Probe CAP-32/33: frame fake com metadados de tela/DPR/subgeometrias.
        if std::env::var_os("SPECTACLE_CAPTURE_FAKE_METADATA").is_some() {
            frame.scale = 2.0;
            frame.logical_x = 100.0;
            frame.logical_y = 50.0;
            frame.screen = Some("HDMI-A-1".to_string());
            frame.title = "Janela Fake".to_string();
            frame.sub_geometries = vec![SubGeometry {
                x: 100.0,
                y: 50.0,
                width: 160.0,
                height: 100.0,
                dpr: 1.0,
            }];
        }
        return Ok(frame);
    }
    let runtime = detect_runtime_platform();
    if let Some(warning) = &runtime.warning {
        eprintln!("{warning}");
    }
    // CAP-34: AllScreensScaled desliga NativeSize (KWin flags & ~NativeSize).
    let options = CaptureOptions {
        include_cursor: include_pointer,
        include_decorations,
        include_shadow,
        native_size: grab_mode != 32,
    };
    match runtime.platform {
        ImagePlatform::KWin => {
            let backend = KWinBackend::connect()?;
            let screens = runtime_screens();
            capture_kwin_frame(&backend, grab_mode, &options, &screens, runtime.is_x11)
        }
        ImagePlatform::Xcb => capture_xcb_frame(grab_mode, &options),
        ImagePlatform::Null => Err(CaptureError::CaptureFailed(
            "No capture backend available".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectacle_capture::PixelFormat;

    #[test]
    fn platform_selection_matches_platform_loader() {
        assert_eq!(
            select_platform_for(None, true, true, false, "wayland"),
            ImagePlatform::KWin
        );
        assert_eq!(
            select_platform_for(None, false, true, false, "wayland"),
            ImagePlatform::Null
        );
        assert_eq!(
            select_platform_for(None, false, false, true, "x11"),
            ImagePlatform::Xcb
        );
        assert_eq!(
            select_platform_for(None, false, false, false, ""),
            ImagePlatform::Null
        );
        assert_eq!(
            select_platform_for(Some("ImagePlatformNull"), true, true, false, "wayland"),
            ImagePlatform::Null
        );
        assert_eq!(
            select_platform_for(Some("ImagePlatformXcb"), true, false, true, "x11"),
            ImagePlatform::Xcb
        );
        assert_eq!(
            select_platform_for(Some("Bogus"), true, false, true, "x11"),
            ImagePlatform::KWin
        );
        // XCB case with XDG_SESSION_TYPE=wayland (XWayland) não vira XCB real.
        assert_eq!(
            select_platform_for(None, false, false, true, "wayland"),
            ImagePlatform::Null
        );
    }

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

    #[test]
    fn platform_modes_match_backends() {
        let (grab, shutter) = platform_modes_for(ImagePlatform::KWin, 1, None);
        assert_eq!(grab.bits(), 77);
        assert_eq!(shutter.bits(), 1);
        let (grab, shutter) = platform_modes_for(ImagePlatform::KWin, 2, None);
        assert_eq!(grab.bits(), 111);
        assert_eq!(shutter.bits(), 1);
        let (grab, shutter) = platform_modes_for(ImagePlatform::Xcb, 1, Some(1));
        assert_eq!(grab.bits(), 93);
        assert_eq!(shutter.bits(), 3);
        let (grab, shutter) = platform_modes_for(ImagePlatform::Xcb, 2, Some(2));
        assert_eq!(grab.bits(), 95);
        assert_eq!(shutter.bits(), 3);
        let (grab, shutter) = platform_modes_for(ImagePlatform::Null, 1, None);
        assert_eq!(grab.bits(), 63);
        assert_eq!(shutter.bits(), 3);
    }

    #[test]
    fn screen_entries_parse_and_map_logical_xy() {
        let entries = vec![
            "HDMI-A-1\t0\t0\t1920\t1080\t1".to_string(),
            "DP-1\t1920\t0\t2560\t1440\t2".to_string(),
        ];
        let screens = parse_screen_entries(&entries);
        assert_eq!(screens.len(), 2);
        assert_eq!(screens[1].name, "DP-1");
        assert_eq!(screens[1].raw_x, 1920.0);
        assert_eq!(screens[1].dpr, 2.0);
        // Wayland: logical position já é a posição de QScreen::geometry.
        assert_eq!(screens[1].logical_xy(false, 2.0), (1920.0, 0.0));
        assert_eq!(
            screens[1].logical_rect(false),
            (1920.0, 0.0, 2560.0, 1440.0)
        );
        // X11: posição de plataforma é dividida pelo DPR.
        assert_eq!(screens[1].logical_xy(true, 2.0), (960.0, 0.0));
        assert_eq!(screens[1].logical_rect(true), (960.0, 0.0, 2560.0, 1440.0));
        assert!(parse_screen_entries(&["bad".to_string()]).is_empty());
    }

    fn solid_image(
        width: u32,
        height: u32,
        rgba: [u8; 4],
        scale: f64,
        logical_x: f64,
        logical_y: f64,
        screen: Option<&str>,
    ) -> CapturedImage {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            data.extend_from_slice(&rgba);
        }
        CapturedImage {
            data,
            width,
            height,
            stride: width * 4,
            format: PixelFormat::Rgba8888,
            scale,
            capture_type: Some("raw".into()),
            screen: screen.map(ToString::to_string),
            caption: Some("Tela".into()),
            logical_x,
            logical_y,
            sub_geometries: Vec::new(),
        }
    }

    #[test]
    fn apply_screen_metadata_uses_screen_name_and_target() {
        let screens = vec![
            ScreenInfo {
                name: "HDMI-A-1".into(),
                raw_x: 0.0,
                raw_y: 0.0,
                width: 1920.0,
                height: 1080.0,
                dpr: 1.0,
            },
            ScreenInfo {
                name: "DP-1".into(),
                raw_x: 1920.0,
                raw_y: 0.0,
                width: 2560.0,
                height: 1440.0,
                dpr: 2.0,
            },
        ];
        let mut image = solid_image(2, 2, [1, 2, 3, 255], 2.0, 0.0, 0.0, Some("DP-1"));
        apply_screen_metadata(&mut image, &screens, false, None);
        assert_eq!((image.logical_x, image.logical_y), (1920.0, 0.0));
        // Em X11 a posição de plataforma é convertida para lógica.
        let mut x11_image = solid_image(2, 2, [1, 2, 3, 255], 2.0, 0.0, 0.0, Some("DP-1"));
        apply_screen_metadata(&mut x11_image, &screens, true, None);
        assert_eq!((x11_image.logical_x, x11_image.logical_y), (960.0, 0.0));
        // Sem metadata de screen, usa a tela alvo de CaptureScreen.
        let mut target_image = solid_image(2, 2, [1, 2, 3, 255], 1.0, 0.0, 0.0, None);
        apply_screen_metadata(&mut target_image, &screens, false, Some(&screens[0]));
        assert_eq!(target_image.screen.as_deref(), Some("HDMI-A-1"));
        assert_eq!((target_image.logical_x, target_image.logical_y), (0.0, 0.0));
    }

    #[test]
    fn compose_screen_captures_same_and_fractional_dpr() {
        // CAP-14: DPRs iguais 2x lado a lado (cada tela 4x2 pixels físicos => 2x1 lógicos).
        let a = solid_image(4, 2, [255, 0, 0, 255], 2.0, 0.0, 0.0, Some("A"));
        let b = solid_image(4, 2, [0, 255, 0, 255], 2.0, 2.0, 0.0, Some("B"));
        let frame = compose_screen_captures(vec![a, b]).unwrap();
        assert_eq!((frame.width, frame.height), (8, 2));
        assert_eq!(frame.scale, 2.0);
        assert_eq!(frame.sub_geometries.len(), 2);
        assert_eq!(
            (frame.sub_geometries[1].x, frame.sub_geometries[1].width),
            (2.0, 2.0)
        );
        assert_eq!(&frame.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&frame.rgba[16..20], &[0, 255, 0, 255]);

        // CAP-15: DPR fracionário 1.0 + 1.5 => canvas ceil(1.5)=2, 2 telas.
        let c = solid_image(2, 2, [255, 0, 0, 255], 1.0, 0.0, 0.0, Some("C"));
        let d = solid_image(3, 3, [0, 0, 255, 255], 1.5, 2.0, 0.0, Some("D"));
        let frame = compose_screen_captures(vec![c, d]).unwrap();
        // União lógica = 2 + 2 = 4 x 2; finalDpr = 2 => 8x4.
        assert_eq!((frame.width, frame.height), (8, 4));
        assert_eq!(frame.scale, 2.0);
        assert_eq!(frame.sub_geometries.len(), 2);
        assert_eq!(frame.sub_geometries[1].dpr, 1.5);
        assert!(subset_pixel(
            &frame.rgba,
            frame.width,
            6,
            1,
            [0, 0, 255, 255]
        ));

        // Single screen preserva caption e logicalXY (early return do C++).
        let single = solid_image(2, 2, [9, 8, 7, 255], 1.0, 10.0, 20.0, Some("S"));
        let frame = compose_screen_captures(vec![single]).unwrap();
        assert_eq!((frame.width, frame.height), (2, 2));
        assert_eq!(frame.title, "Tela");
        assert_eq!((frame.logical_x, frame.logical_y), (10.0, 20.0));
        assert_eq!(frame.screen.as_deref(), Some("S"));
    }

    fn subset_pixel(rgba: &[u8], width: u32, x: u32, y: u32, expected: [u8; 4]) -> bool {
        let i = (y * width + x) as usize * 4;
        rgba.get(i..i + 4) == Some(expected.as_slice())
    }

    #[test]
    fn sub_geometries_string_formats_ffi_metadata() {
        let sub = vec![
            SubGeometry {
                x: 0.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
                dpr: 1.0,
            },
            SubGeometry {
                x: 1920.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0,
                dpr: 1.5,
            },
        ];
        assert_eq!(
            sub_geometries_string(&sub),
            "0,0,1920,1080,1;1920,0,1280,720,1.5"
        );
        assert_eq!(sub_geometries_string(&[]), "");
    }
}
