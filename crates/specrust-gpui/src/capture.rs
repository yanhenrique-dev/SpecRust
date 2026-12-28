//! Captura de imagem em Rust puro (KWin ScreenShot3/2, XCB e Null), sem Qt.
//!
//! Porta a lógica de `specrust-qt/src/capture_flow.rs` trocando `QScreen`/
//! `QGuiApplication` por XRandR (`x11rb`) e variáveis de ambiente Wayland/X11.
use specrust_capture::composition::{ScreenCapture, SubGeometry, combine_images};
use specrust_capture::orchestration::{GrabModeSet, ShutterModes};
use specrust_capture::{
    CaptureBackend, CaptureError, CaptureOptions, CapturedImage, InteractiveKind,
};
use specrust_capture_kwin::KWinBackend;
use specrust_capture_xcb::XcbBackend;
use specrust_cli::platform::{ImagePlatform, select_image_platform};
use specrust_domain::{CaptureMode, GrabMode};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection as WaylandConnection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
use x11rb::connection::Connection as _;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::ConnectionExt as _;

pub const GRAB_ALL_SCREENS: i32 = 1;
pub const GRAB_CURRENT_SCREEN: i32 = 2;
pub const GRAB_ACTIVE_WINDOW: i32 = 4;
pub const GRAB_WINDOW_UNDER_CURSOR: i32 = 8;
pub const GRAB_TRANSIENT_WITH_PARENT: i32 = 16;
pub const GRAB_ALL_SCREENS_SCALED: i32 = 32;
pub const GRAB_REGION: i32 = 64;

pub fn grab_bits_for_grab_mode(mode: GrabMode) -> i32 {
    match mode {
        GrabMode::AllScreens => GRAB_ALL_SCREENS,
        GrabMode::CurrentScreen => GRAB_CURRENT_SCREEN,
        GrabMode::ActiveWindow => GRAB_ACTIVE_WINDOW,
        GrabMode::WindowUnderCursor | GrabMode::TransientWithParent => GRAB_WINDOW_UNDER_CURSOR,
        GrabMode::AllScreensScaled => GRAB_ALL_SCREENS_SCALED,
        GrabMode::PerScreenImageNative => GRAB_REGION,
    }
}

pub fn grab_mode_for_capture_mode(mode: CaptureMode) -> i32 {
    match mode {
        CaptureMode::RectangularRegion => GRAB_REGION,
        CaptureMode::AllScreens | CaptureMode::FullScreen => GRAB_ALL_SCREENS,
        CaptureMode::AllScreensScaled => GRAB_ALL_SCREENS_SCALED,
        CaptureMode::CurrentScreen => GRAB_CURRENT_SCREEN,
        CaptureMode::ActiveWindow => GRAB_ACTIVE_WINDOW,
        CaptureMode::WindowUnderCursor => GRAB_WINDOW_UNDER_CURSOR,
    }
}

/// Contexto de plataforma detectado pelos envs (sem QPA do Qt).
pub fn platform_environment() -> (bool, bool, String) {
    let xdg = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let is_wayland =
        xdg.eq_ignore_ascii_case("wayland") || std::env::var_os("WAYLAND_DISPLAY").is_some();
    let is_x11 =
        !is_wayland && (xdg.eq_ignore_ascii_case("x11") || std::env::var_os("DISPLAY").is_some());
    (is_wayland, is_x11, xdg)
}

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
    pub kwin_backend: Option<&'static str>,
    pub warning: Option<String>,
}

pub fn detect_runtime_platform() -> RuntimePlatform {
    let (is_wayland, is_x11, xdg) = platform_environment();
    let env_override = std::env::var("SPECRUST_IMAGE_PLATFORM").ok();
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
    pub fn logical_xy(&self, is_x11: bool, scale: f64) -> (f64, f64) {
        map_from_platform_point(is_x11, self.raw_x, self.raw_y, scale)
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

pub fn env_scale_factor() -> f64 {
    for key in [
        "SPECRUST_SCALE_FACTOR",
        "QT_SCALE_FACTOR",
        "GDK_SCALE",
        "SPECRUST_DPI_SCALE",
    ] {
        if let Ok(value) = std::env::var(key)
            && let Ok(parsed) = value.trim().parse::<f64>()
            && parsed > 0.0
        {
            return parsed;
        }
    }
    1.0
}

pub fn device_pixel_ratio() -> f64 {
    env_scale_factor()
}

fn x11_screens() -> Result<Vec<ScreenInfo>, String> {
    let (connection, screen_num) = x11rb::connect(None).map_err(|error| error.to_string())?;
    let root = connection.setup().roots[screen_num].root;
    let reply = connection
        .randr_get_monitors(root, true)
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?;
    let dpr = env_scale_factor();
    let mut screens = Vec::with_capacity(reply.monitors.len());
    for monitor in reply.monitors {
        let name = if monitor.name != 0 {
            connection
                .get_atom_name(monitor.name)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|atom| String::from_utf8_lossy(&atom.name).into_owned())
                .unwrap_or_else(|| format!("monitor-{}", screens.len()))
        } else {
            format!("monitor-{}", screens.len())
        };
        screens.push(ScreenInfo {
            name,
            raw_x: monitor.x as f64,
            raw_y: monitor.y as f64,
            width: monitor.width as f64,
            height: monitor.height as f64,
            dpr,
        });
    }
    Ok(screens)
}

#[derive(Default, Debug, Clone)]
struct WaylandOutputInfo {
    name: String,
    logical_x: i32,
    logical_y: i32,
    logical_width: i32,
    logical_height: i32,
    geometry_x: i32,
    geometry_y: i32,
    mode_width: i32,
    mode_height: i32,
    scale: i32,
}

#[derive(Default)]
struct WaylandOutputState {
    outputs: Vec<WaylandOutputInfo>,
    wl_outputs: Vec<wl_output::WlOutput>,
    xdg_outputs: Vec<zxdg_output_v1::ZxdgOutputV1>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for WaylandOutputState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &WaylandConnection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, usize> for WaylandOutputState {
    fn event(
        state: &mut Self,
        _proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        index: &usize,
        _conn: &WaylandConnection,
        _qh: &QueueHandle<Self>,
    ) {
        let Some(info) = state.outputs.get_mut(*index) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => info.name = name,
            wl_output::Event::Scale { factor } => info.scale = factor,
            wl_output::Event::Geometry { x, y, .. } => {
                info.geometry_x = x;
                info.geometry_y = y;
            }
            wl_output::Event::Mode {
                flags,
                width,
                height,
                ..
            } => {
                if let WEnum::Value(flags) = flags
                    && flags.contains(wl_output::Mode::Current)
                {
                    info.mode_width = width;
                    info.mode_height = height;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for WaylandOutputState {
    fn event(
        _state: &mut Self,
        _proxy: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
        _event: <zxdg_output_manager_v1::ZxdgOutputManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &WaylandConnection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, usize> for WaylandOutputState {
    fn event(
        state: &mut Self,
        _proxy: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        index: &usize,
        _conn: &WaylandConnection,
        _qh: &QueueHandle<Self>,
    ) {
        let Some(info) = state.outputs.get_mut(*index) else {
            return;
        };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                info.logical_x = x;
                info.logical_y = y;
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                info.logical_width = width;
                info.logical_height = height;
            }
            zxdg_output_v1::Event::Name { name } => {
                info.name = name;
            }
            _ => {}
        }
    }
}

fn wayland_screens() -> Result<Vec<ScreenInfo>, String> {
    let connection = WaylandConnection::connect_to_env().map_err(|error| error.to_string())?;
    let (globals, mut queue) = registry_queue_init::<WaylandOutputState>(&connection)
        .map_err(|error| error.to_string())?;
    let qh = queue.handle();
    let registry = globals.registry();
    let output_globals: Vec<(u32, u32)> = globals.contents().with_list(|globals| {
        globals
            .iter()
            .filter(|global| global.interface == "wl_output")
            .map(|global| (global.name, global.version))
            .collect()
    });
    let manager: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1> =
        globals.bind(&qh, 1..=3, ()).ok();
    let mut state = WaylandOutputState::default();
    for (index, (name, version)) in output_globals.into_iter().enumerate() {
        state.outputs.push(WaylandOutputInfo::default());
        let wl_output =
            registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), &qh, index);
        if let Some(manager) = &manager {
            let xdg = manager.get_xdg_output(&wl_output, &qh, index);
            state.xdg_outputs.push(xdg);
        }
        state.wl_outputs.push(wl_output);
    }
    connection.flush().map_err(|error| error.to_string())?;
    let _ = queue.roundtrip(&mut state);
    let _ = queue.roundtrip(&mut state);
    if std::env::var_os("SPECRUST_DEBUG_SCREENS").is_some() {
        eprintln!(
            "WAYLAND_DEBUG manager={} outputs={:?}",
            manager.is_some(),
            state.outputs
        );
    }
    let env_dpr = env_scale_factor();
    let mut screens = Vec::with_capacity(state.outputs.len());
    for (index, output) in state.outputs.iter().enumerate() {
        let name = if output.name.is_empty() {
            format!("Virtual-{index}")
        } else {
            output.name.clone()
        };
        let logical_width = if output.logical_width > 0 {
            output.logical_width
        } else if output.mode_width > 0 && output.scale > 1 {
            (output.mode_width + output.scale - 1) / output.scale
        } else {
            output.mode_width
        };
        let logical_height = if output.logical_height > 0 {
            output.logical_height
        } else if output.mode_height > 0 && output.scale > 1 {
            (output.mode_height + output.scale - 1) / output.scale
        } else {
            output.mode_height
        };
        let mut width = if logical_width > 0 {
            logical_width
        } else {
            1920
        } as f64;
        let mut height = if logical_height > 0 {
            logical_height
        } else {
            1080
        } as f64;
        let dpr = if output.mode_width > 0
            && output.logical_width > 0
            && output.mode_width != output.logical_width
        {
            output.mode_width as f64 / output.logical_width as f64
        } else if output.scale > 0 {
            output.scale as f64
        } else {
            env_dpr
        };
        if output.logical_width <= 0 && output.mode_width > 0 {
            width /= dpr;
            height /= dpr;
        }
        let x = if output.logical_width > 0 || output.logical_height > 0 {
            output.logical_x
        } else {
            output.geometry_x
        };
        let y = if output.logical_width > 0 || output.logical_height > 0 {
            output.logical_y
        } else {
            output.geometry_y
        };
        screens.push(ScreenInfo {
            name,
            raw_x: x as f64,
            raw_y: y as f64,
            width,
            height,
            dpr,
        });
    }
    Ok(screens)
}

pub fn runtime_screens(is_x11: bool) -> Vec<ScreenInfo> {
    if is_x11 {
        x11_screens().unwrap_or_default()
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        wayland_screens().unwrap_or_default()
    } else {
        Vec::new()
    }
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
    pub fn sub_geometries_string(&self) -> String {
        self.sub_geometries
            .iter()
            .map(|g| format!("{},{},{},{},{}", g.x, g.y, g.width, g.height, g.dpr))
            .collect::<Vec<_>>()
            .join(";")
    }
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
        title: "SpecRust".to_string(),
        backend: "fake",
        logical_x: 0.0,
        logical_y: 0.0,
        screen: None,
        sub_geometries: Vec::new(),
    }
}

pub(crate) fn frame_from_image(
    image: CapturedImage,
    backend: &'static str,
) -> Result<CaptureFrame, CaptureError> {
    let rgba = image.to_rgba8()?;
    Ok(CaptureFrame {
        rgba,
        width: image.width,
        height: image.height,
        scale: image.scale,
        title: image.caption.unwrap_or_else(|| "SpecRust".to_string()),
        backend,
        logical_x: image.logical_x,
        logical_y: image.logical_y,
        screen: image.screen,
        sub_geometries: image.sub_geometries,
    })
}

pub fn apply_screen_metadata(
    image: &mut CapturedImage,
    screens: &[ScreenInfo],
    is_x11: bool,
    target_screen: Option<&ScreenInfo>,
) {
    let matching = image
        .screen
        .as_deref()
        .and_then(|id| screens.iter().find(|screen| screen.name == id))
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
        title: "SpecRust".to_string(),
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
        GRAB_ALL_SCREENS | GRAB_ALL_SCREENS_SCALED | GRAB_REGION => {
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
        GRAB_CURRENT_SCREEN => {
            if let Some(screen) = screens.first() {
                let mut image = backend.capture_screen(&screen.name, options)?;
                apply_screen_metadata(&mut image, screens, is_x11, Some(screen));
                frame_from_image(image, "kwin")
            } else {
                let mut image = backend.capture_active_screen(options)?;
                apply_screen_metadata(&mut image, screens, is_x11, None);
                frame_from_image(image, "kwin")
            }
        }
        GRAB_ACTIVE_WINDOW => {
            let mut image = backend.capture_active_window(options)?;
            apply_screen_metadata(&mut image, screens, is_x11, None);
            frame_from_image(image, "kwin")
        }
        GRAB_WINDOW_UNDER_CURSOR | GRAB_TRANSIENT_WITH_PARENT => {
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
        GRAB_ALL_SCREENS | GRAB_ALL_SCREENS_SCALED | GRAB_REGION => {
            backend.capture_workspace(options)?
        }
        GRAB_CURRENT_SCREEN => backend.capture_active_screen(options)?,
        GRAB_ACTIVE_WINDOW => backend.capture_active_window(options)?,
        GRAB_WINDOW_UNDER_CURSOR => {
            backend.capture_interactive(InteractiveKind::Window, options)?
        }
        GRAB_TRANSIENT_WITH_PARENT => backend.capture_transient_with_parent(options)?,
        other => {
            return Err(CaptureError::CaptureFailed(format!(
                "unsupported grab mode {other}"
            )));
        }
    };
    let dpr = device_pixel_ratio();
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
    if std::env::var_os("SPECRUST_CAPTURE_FAKE").is_some() {
        if std::env::var_os("SPECRUST_CAPTURE_FAKE_CANCEL").is_some() {
            return Err(CaptureError::Cancelled);
        }
        let mut frame = fake_frame(320, 200, 7);
        if std::env::var_os("SPECRUST_CAPTURE_FAKE_METADATA").is_some() {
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
    let options = CaptureOptions {
        include_cursor: include_pointer,
        include_decorations,
        include_shadow,
        native_size: grab_mode != GRAB_ALL_SCREENS_SCALED,
    };
    match runtime.platform {
        ImagePlatform::KWin => {
            let backend = KWinBackend::connect()?;
            let screens = runtime_screens(runtime.is_x11);
            capture_kwin_frame(&backend, grab_mode, &options, &screens, runtime.is_x11)
        }
        ImagePlatform::Xcb => capture_xcb_frame(grab_mode, &options),
        ImagePlatform::Null => Err(CaptureError::CaptureFailed(
            "No capture backend available".to_string(),
        )),
    }
}

/// Mantém um backend conectado para capturar quadros consecutivos (gravação).
pub struct FrameGrabber {
    platform: ImagePlatform,
    is_x11: bool,
    screens: Vec<ScreenInfo>,
    options: CaptureOptions,
    kwin: Option<KWinBackend>,
    xcb: Option<XcbBackend>,
}

impl FrameGrabber {
    pub fn new(
        include_pointer: bool,
        include_decorations: bool,
        include_shadow: bool,
    ) -> Result<Self, CaptureError> {
        let runtime = detect_runtime_platform();
        let screens = runtime_screens(runtime.is_x11);
        let options = CaptureOptions {
            include_cursor: include_pointer,
            include_decorations,
            include_shadow,
            native_size: true,
        };
        let kwin = if matches!(runtime.platform, ImagePlatform::KWin) {
            Some(KWinBackend::connect()?)
        } else {
            None
        };
        let xcb = if matches!(runtime.platform, ImagePlatform::Xcb) {
            Some(XcbBackend::connect()?)
        } else {
            None
        };
        Ok(Self {
            platform: runtime.platform,
            is_x11: runtime.is_x11,
            screens,
            options,
            kwin,
            xcb,
        })
    }

    /// Captura o workspace inteiro com o backend já conectado.
    pub fn grab_workspace(&mut self) -> Result<CaptureFrame, CaptureError> {
        match self.platform {
            ImagePlatform::KWin => {
                let backend = self.kwin.as_ref().ok_or_else(|| {
                    CaptureError::CaptureFailed("KWin indisponível para gravação".into())
                })?;
                capture_kwin_frame(
                    backend,
                    GRAB_ALL_SCREENS,
                    &self.options,
                    &self.screens,
                    self.is_x11,
                )
            }
            ImagePlatform::Xcb => {
                let backend = self.xcb.as_ref().ok_or_else(|| {
                    CaptureError::CaptureFailed("XCB indisponível para gravação".into())
                })?;
                let mut image = backend.capture_workspace(&self.options)?;
                let dpr = device_pixel_ratio();
                if dpr > 0.0 && (dpr - 1.0).abs() > f64::EPSILON {
                    image.scale = dpr;
                }
                frame_from_image(image, "xcb")
            }
            ImagePlatform::Null => Err(CaptureError::CaptureFailed(
                "nenhum backend de captura disponível para gravação".into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            select_platform_for(Some("Bogus"), true, false, true, "x11"),
            ImagePlatform::KWin
        );
    }

    #[test]
    fn logical_point_mapping_divides_only_on_x11() {
        assert_eq!(
            map_from_platform_point(true, 150.0, 90.0, 1.5),
            (100.0, 60.0)
        );
        assert_eq!(
            map_from_platform_point(false, 150.0, 90.0, 1.5),
            (150.0, 90.0)
        );
        assert_eq!(
            map_from_platform_point(true, 150.0, 90.0, 0.0),
            (150.0, 90.0)
        );
    }

    #[test]
    fn screen_entries_parse_and_skip_invalid() {
        let entries = vec![
            "Virtual-0\t0\t0\t480\t300\t1.5".to_string(),
            "Virtual-1\t480\t0\t480\t300\t1.5".to_string(),
            "bad".to_string(),
        ];
        let screens = parse_screen_entries(&entries);
        assert_eq!(screens.len(), 2);
        assert_eq!(screens[0].name, "Virtual-0");
        assert_eq!(screens[1].raw_x, 480.0);
        assert_eq!(screens[0].dpr, 1.5);
    }

    #[test]
    fn fake_frame_has_rgba_pixels_and_metadata() {
        let frame = fake_frame(8, 4, 3);
        assert_eq!(frame.rgba.len(), 8 * 4 * 4);
        assert_eq!(frame.width, 8);
        assert_eq!(frame.backend, "fake");
        assert_eq!(frame.title, "SpecRust");
    }

    #[test]
    fn grab_mode_enum_maps_to_legacy_bits() {
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::AllScreens),
            GRAB_ALL_SCREENS
        );
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::CurrentScreen),
            GRAB_CURRENT_SCREEN
        );
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::ActiveWindow),
            GRAB_ACTIVE_WINDOW
        );
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::WindowUnderCursor),
            GRAB_WINDOW_UNDER_CURSOR
        );
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::TransientWithParent),
            GRAB_WINDOW_UNDER_CURSOR
        );
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::AllScreensScaled),
            GRAB_ALL_SCREENS_SCALED
        );
        assert_eq!(
            grab_bits_for_grab_mode(GrabMode::PerScreenImageNative),
            GRAB_REGION
        );
    }

    #[test]
    fn capture_mode_maps_to_legacy_grab_bits() {
        assert_eq!(grab_mode_for_capture_mode(CaptureMode::AllScreens), 1);
        assert_eq!(
            grab_mode_for_capture_mode(CaptureMode::AllScreensScaled),
            32
        );
        assert_eq!(grab_mode_for_capture_mode(CaptureMode::CurrentScreen), 2);
        assert_eq!(grab_mode_for_capture_mode(CaptureMode::ActiveWindow), 4);
        assert_eq!(
            grab_mode_for_capture_mode(CaptureMode::WindowUnderCursor),
            8
        );
        assert_eq!(
            grab_mode_for_capture_mode(CaptureMode::RectangularRegion),
            64
        );
    }
}
