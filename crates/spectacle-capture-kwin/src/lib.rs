//! KWin capture backend: ScreenShot3 when available, ScreenShot2 fallback
//! (KWin 6.8.4 local exposes only ScreenShot2).
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::OwnedFd as StdOwnedFd;
use std::time::Duration;

use spectacle_capture::orchestration::{GrabModeSet, ShutterModes};
use spectacle_capture::{
    CaptureArea, CaptureBackend, CaptureError, CaptureOptions, CapturedImage, InteractiveKind,
    PixelFormat,
};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder as BlockingConnectionBuilder;
use zbus::zvariant::{OwnedFd as ZOwnedFd, Value};

const KWIN_SERVICE: &str = "org.kde.KWin";
const SHOT3_PATH: &str = "/org/kde/KWin/ScreenShot3";
const SHOT3_IFACE: &str = "org.kde.KWin.ScreenShot3";
const SHOT2_PATH: &str = "/org/kde/KWin/ScreenShot2";
const SHOT2_IFACE: &str = "org.kde.KWin.ScreenShot2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenShotVersion {
    /// org.kde.KWin.ScreenShot3: reply is (fd, metadata), options carry flags.
    V3,
    /// org.kde.KWin.ScreenShot2: caller passes a pipe fd, reply is (metadata,).
    V2,
}

impl ScreenShotVersion {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V3 => "ScreenShot3",
            Self::V2 => "ScreenShot2",
        }
    }
}

enum ShotRequest<'a> {
    Workspace,
    ActiveScreen,
    Screen(&'a str),
    ActiveWindow,
    Interactive(InteractiveKind),
    Area(CaptureArea),
}

/// Blocking KWin D-Bus capture backend. Clone is cheap (zbus Connection is shared).
pub const NORMAL_CALL_TIMEOUT_MS: u64 = 4_000;
pub const INTERACTIVE_CALL_TIMEOUT_MS: u64 = 60_000;

/// CAP-11: timeout dos métodos KWin (4 s normais; 60 s no CaptureInteractive).
pub const fn method_timeout_ms(method_name: &str) -> u64 {
    if matches!(method_name.as_bytes(), b"CaptureInteractive") {
        INTERACTIVE_CALL_TIMEOUT_MS
    } else {
        NORMAL_CALL_TIMEOUT_MS
    }
}

#[derive(Clone)]
pub struct KWinBackend {
    conn: Connection,
    conn_interactive: Connection,
    version: ScreenShotVersion,
}

impl KWinBackend {
    /// Connect to the session bus and detect which ScreenShot interface KWin exposes.
    pub fn connect() -> Result<Self, CaptureError> {
        let conn = BlockingConnectionBuilder::session()
            .map_err(|e| CaptureError::Dbus(e.to_string()))?
            .method_timeout(Duration::from_millis(NORMAL_CALL_TIMEOUT_MS))
            .build()
            .map_err(|e| CaptureError::Dbus(e.to_string()))?;
        let conn_interactive = BlockingConnectionBuilder::session()
            .map_err(|e| CaptureError::Dbus(e.to_string()))?
            .method_timeout(Duration::from_millis(INTERACTIVE_CALL_TIMEOUT_MS))
            .build()
            .map_err(|e| CaptureError::Dbus(e.to_string()))?;
        let version = detect_version(&conn)?;
        Ok(Self {
            conn,
            conn_interactive,
            version,
        })
    }

    pub fn with_connection(conn: Connection) -> Result<Self, CaptureError> {
        let version = detect_version(&conn)?;
        Ok(Self {
            conn: conn.clone(),
            conn_interactive: conn,
            version,
        })
    }

    pub const fn version(&self) -> ScreenShotVersion {
        self.version
    }

    /// CAP-11: timeouts efetivos das conexões normal (4 s) e interativa (60 s).
    pub fn call_timeouts(&self) -> (Option<Duration>, Option<Duration>) {
        (
            self.conn.method_timeout(),
            self.conn_interactive.method_timeout(),
        )
    }

    /// CAP-26: ImagePlatformKWin::updateSupportedGrabModes / supportedShutterModes.
    pub const fn supported_grab_modes(&self, screen_count: usize) -> GrabModeSet {
        GrabModeSet::kwin(screen_count)
    }

    pub const fn supported_shutter_modes(&self) -> ShutterModes {
        ShutterModes::kwin()
    }

    fn capture(
        &self,
        request: ShotRequest<'_>,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        match self.version {
            ScreenShotVersion::V2 => self.capture_v2(request, options),
            ScreenShotVersion::V3 => self.capture_v3(request, options),
        }
    }

    fn capture_v2(
        &self,
        request: ShotRequest<'_>,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let opts = options_v2(options);
        let (mut reader, writer) = std::io::pipe().map_err(|e| CaptureError::Io(e.to_string()))?;
        let writer_fd: ZOwnedFd = StdOwnedFd::from(writer).into();
        let interactive = matches!(&request, ShotRequest::Interactive(_));
        let conn = if interactive {
            &self.conn_interactive
        } else {
            &self.conn
        };

        let reply = match request {
            ShotRequest::Workspace => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT2_PATH,
                Some(SHOT2_IFACE),
                "CaptureWorkspace",
                &(&opts, writer_fd),
            ),
            ShotRequest::ActiveScreen => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT2_PATH,
                Some(SHOT2_IFACE),
                "CaptureActiveScreen",
                &(&opts, writer_fd),
            ),
            ShotRequest::Screen(name) => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT2_PATH,
                Some(SHOT2_IFACE),
                "CaptureScreen",
                &(name, &opts, writer_fd),
            ),
            ShotRequest::ActiveWindow => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT2_PATH,
                Some(SHOT2_IFACE),
                "CaptureActiveWindow",
                &(&opts, writer_fd),
            ),
            ShotRequest::Interactive(kind) => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT2_PATH,
                Some(SHOT2_IFACE),
                "CaptureInteractive",
                &(kind as u32, &opts, writer_fd),
            ),
            ShotRequest::Area(area) => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT2_PATH,
                Some(SHOT2_IFACE),
                "CaptureArea",
                &(area.x, area.y, area.width, area.height, &opts, writer_fd),
            ),
        }
        .map_err(map_dbus_error)?;

        // O write end local já foi consumido pela mensagem; ler até EOF.
        let mut data = Vec::new();
        reader
            .read_to_end(&mut data)
            .map_err(|e| CaptureError::Io(e.to_string()))?;

        let body = reply.body();
        let (meta,): (HashMap<String, Value>,) = body
            .deserialize()
            .map_err(|e| CaptureError::InvalidMetadata(e.to_string()))?;
        parse_captured(data, &meta)
    }

    fn capture_v3(
        &self,
        request: ShotRequest<'_>,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        let opts = options_v3(options);
        let interactive = matches!(&request, ShotRequest::Interactive(_));
        let conn = if interactive {
            &self.conn_interactive
        } else {
            &self.conn
        };

        let reply = match request {
            ShotRequest::Workspace => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT3_PATH,
                Some(SHOT3_IFACE),
                "CaptureWorkspace",
                &opts,
            ),
            ShotRequest::ActiveScreen => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT3_PATH,
                Some(SHOT3_IFACE),
                "CaptureActiveScreen",
                &opts,
            ),
            ShotRequest::Screen(name) => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT3_PATH,
                Some(SHOT3_IFACE),
                "CaptureScreen",
                &(name, &opts),
            ),
            ShotRequest::ActiveWindow => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT3_PATH,
                Some(SHOT3_IFACE),
                "CaptureActiveWindow",
                &opts,
            ),
            ShotRequest::Interactive(kind) => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT3_PATH,
                Some(SHOT3_IFACE),
                "CaptureInteractive",
                &(kind as u32, &opts),
            ),
            ShotRequest::Area(area) => conn.call_method(
                Some(KWIN_SERVICE),
                SHOT3_PATH,
                Some(SHOT3_IFACE),
                "CaptureArea",
                &(area.x, area.y, area.width, area.height, &opts),
            ),
        }
        .map_err(map_dbus_error)?;

        let body = reply.body();
        let (fd, meta): (ZOwnedFd, HashMap<String, Value>) = body
            .deserialize()
            .map_err(|e| CaptureError::InvalidMetadata(e.to_string()))?;
        let owned: StdOwnedFd = fd.into();
        let mut file = File::from(owned);
        let mut data = Vec::new();
        file.read_to_end(&mut data)
            .map_err(|e| CaptureError::Io(e.to_string()))?;
        parse_captured(data, &meta)
    }
}

impl CaptureBackend for KWinBackend {
    fn backend_name(&self) -> &'static str {
        match self.version {
            ScreenShotVersion::V3 => "kwin-screenshot3",
            ScreenShotVersion::V2 => "kwin-screenshot2",
        }
    }

    fn capture_workspace(&self, options: &CaptureOptions) -> Result<CapturedImage, CaptureError> {
        self.capture(ShotRequest::Workspace, options)
    }

    fn capture_active_screen(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.capture(ShotRequest::ActiveScreen, options)
    }

    fn capture_screen(
        &self,
        screen: &str,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.capture(ShotRequest::Screen(screen), options)
    }

    fn capture_active_window(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.capture(ShotRequest::ActiveWindow, options)
    }

    fn capture_interactive(
        &self,
        kind: InteractiveKind,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.capture(ShotRequest::Interactive(kind), options)
    }

    fn capture_area(
        &self,
        area: CaptureArea,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError> {
        self.capture(ShotRequest::Area(area), options)
    }
}

/// CAP-03/16: detect ScreenShot3 first, then ScreenShot2, using a path probe.
pub fn detect_version_from(
    mut available: impl FnMut(&str) -> bool,
) -> Result<ScreenShotVersion, CaptureError> {
    for (path, version) in [
        (SHOT3_PATH, ScreenShotVersion::V3),
        (SHOT2_PATH, ScreenShotVersion::V2),
    ] {
        if available(path) {
            return Ok(version);
        }
    }
    Err(CaptureError::BackendUnavailable(
        "org.kde.KWin.ScreenShot3/ScreenShot2 não encontrados".to_string(),
    ))
}

/// Detect ScreenShot3 first, then ScreenShot2, by D-Bus introspection.
pub fn detect_version(conn: &Connection) -> Result<ScreenShotVersion, CaptureError> {
    detect_version_from(|path| {
        conn.call_method(
            Some(KWIN_SERVICE),
            path,
            Some("org.freedesktop.DBus.Introspectable"),
            "Introspect",
            &(),
        )
        .is_ok()
    })
}

fn map_error_name(name: &str, detail: Option<&str>) -> CaptureError {
    if name == "org.kde.KWin.ScreenShot3.Error.Cancelled"
        || name == "org.kde.KWin.ScreenShot2.Error.Cancelled"
        || name == "org.kde.KWin.Error.UserCancel"
    {
        return CaptureError::Cancelled;
    }
    CaptureError::Dbus(format!("{name}: {}", detail.unwrap_or("sem detalhe")))
}

fn map_dbus_error(error: zbus::Error) -> CaptureError {
    if let zbus::Error::MethodError(name, detail, _) = &error {
        return map_error_name(name.as_str(), detail.as_deref());
    }
    CaptureError::Dbus(error.to_string())
}

/// ScreenShot2 options (like the 6.8.4 backend): booleans explicit, native-resolution when true.
fn options_v2(options: &CaptureOptions) -> HashMap<&'static str, Value<'_>> {
    let mut map: HashMap<&'static str, Value> = HashMap::new();
    map.insert("include-cursor", Value::from(options.include_cursor));
    map.insert(
        "include-decoration",
        Value::from(options.include_decorations),
    );
    map.insert("include-shadow", Value::from(options.include_shadow));
    if options.native_size {
        map.insert("native-resolution", Value::from(true));
    }
    map
}

/// ScreenShot3 options, mirroring ImagePlatformKWin.cpp screenShotFlagsToVardict.
fn options_v3(options: &CaptureOptions) -> HashMap<&'static str, Value<'_>> {
    let mut map: HashMap<&'static str, Value> = HashMap::new();
    if options.include_cursor {
        map.insert("include-cursor", Value::from(true));
    }
    if options.include_decorations {
        map.insert("include-decoration", Value::from(true));
    }
    map.insert("include-shadow", Value::from(options.include_shadow));
    if options.native_size {
        map.insert("native-resolution", Value::from(true));
    }
    map
}

fn meta_u32(meta: &HashMap<String, Value<'_>>, key: &str) -> Option<u32> {
    match meta.get(key)? {
        Value::U32(v) => Some(*v),
        Value::I32(v) if *v >= 0 => Some(*v as u32),
        Value::U64(v) if *v <= u32::MAX as u64 => Some(*v as u32),
        _ => None,
    }
}

fn meta_f64(meta: &HashMap<String, Value<'_>>, key: &str) -> Option<f64> {
    match meta.get(key)? {
        Value::F64(v) => Some(*v),
        Value::U32(v) => Some(*v as f64),
        Value::I32(v) => Some(*v as f64),
        _ => None,
    }
}

fn meta_string(meta: &HashMap<String, Value<'_>>, key: &str) -> Option<String> {
    match meta.get(key)? {
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

/// Convert raw fd bytes + KWin metadata map into a validated CapturedImage.
pub fn parse_captured(
    data: Vec<u8>,
    meta: &HashMap<String, Value<'_>>,
) -> Result<CapturedImage, CaptureError> {
    let width = meta_u32(meta, "width")
        .ok_or_else(|| CaptureError::InvalidMetadata("width ausente/invalido".into()))?;
    let height = meta_u32(meta, "height")
        .ok_or_else(|| CaptureError::InvalidMetadata("height ausente/invalido".into()))?;
    let stride = meta_u32(meta, "stride")
        .ok_or_else(|| CaptureError::InvalidMetadata("stride ausente/invalido".into()))?;
    let format_raw = meta_u32(meta, "format")
        .ok_or_else(|| CaptureError::InvalidMetadata("format ausente/invalido".into()))?;
    let capture_type = meta_string(meta, "type");
    if let Some(kind) = capture_type.as_deref()
        && kind != "raw"
    {
        return Err(CaptureError::InvalidMetadata(format!(
            "Unsupported KWin screenshot type metadata: {kind}"
        )));
    }
    let image = CapturedImage {
        data,
        width,
        height,
        stride,
        format: PixelFormat::from_qimage_format(format_raw),
        scale: meta_f64(meta, "scale").unwrap_or(1.0),
        capture_type,
        screen: meta_string(meta, "screen"),
        caption: meta_string(meta, "caption"),
        logical_x: 0.0,
        logical_y: 0.0,
        sub_geometries: Vec::new(),
    };
    image.validate()?;
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(entries: &[(&str, Value<'static>)]) -> HashMap<String, Value<'static>> {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn options_v2_and_v3_match_screencast_flags() {
        let opts = CaptureOptions {
            include_cursor: false,
            include_decorations: false,
            include_shadow: true,
            native_size: true,
        };
        let v2 = options_v2(&opts);
        assert_eq!(v2.get("include-cursor"), Some(&Value::from(false)));
        assert_eq!(v2.get("include-decoration"), Some(&Value::from(false)));
        assert_eq!(v2.get("include-shadow"), Some(&Value::from(true)));
        assert_eq!(v2.get("native-resolution"), Some(&Value::from(true)));

        // V3 (ImagePlatformKWin.cpp): false cursor/decoration are omitted, shadow always present.
        let v3 = options_v3(&opts);
        assert!(!v3.contains_key("include-cursor"));
        assert!(!v3.contains_key("include-decoration"));
        assert_eq!(v3.get("include-shadow"), Some(&Value::from(true)));
        assert_eq!(v3.get("native-resolution"), Some(&Value::from(true)));

        let all = CaptureOptions {
            include_cursor: true,
            include_decorations: true,
            include_shadow: false,
            native_size: false,
        };
        let v3_all = options_v3(&all);
        assert_eq!(v3_all.get("include-cursor"), Some(&Value::from(true)));
        assert_eq!(v3_all.get("include-decoration"), Some(&Value::from(true)));
        assert_eq!(v3_all.get("include-shadow"), Some(&Value::from(false)));
        assert!(!v3_all.contains_key("native-resolution"));
        let v2_min = options_v2(&all);
        assert_eq!(v2_min.get("include-cursor"), Some(&Value::from(true)));
        assert_eq!(v2_min.get("include-shadow"), Some(&Value::from(false)));
        assert!(!v2_min.contains_key("native-resolution"));
    }

    #[test]
    fn parse_captured_parses_metadata_and_validates_buffer() {
        // Mesmo formato do ScreenShot2 do spike F0: 64x64, stride 256, format 16, scale 1.
        let m = meta(&[
            ("width", Value::from(64u32)),
            ("height", Value::from(64u32)),
            ("stride", Value::from(256u32)),
            ("format", Value::from(16u32)),
            ("scale", Value::from(1.0f64)),
            ("type", Value::Str("raw".into())),
            ("screen", Value::Str("HDMI-A-1".into())),
            ("caption", Value::Str("Janela".into())),
        ]);
        let data = vec![0u8; 64 * 256];
        let img = parse_captured(data, &m).unwrap();
        assert_eq!((img.width, img.height, img.stride), (64, 64, 256));
        assert_eq!(img.format, PixelFormat::RgbX8888);
        assert_eq!(img.scale, 1.0);
        assert_eq!(img.capture_type.as_deref(), Some("raw"));
        assert_eq!(img.screen.as_deref(), Some("HDMI-A-1"));
        assert_eq!(img.caption.as_deref(), Some("Janela"));
        assert_eq!(img.to_rgba8().unwrap().len(), 64 * 64 * 4);
    }

    #[test]
    fn parse_captured_accepts_i32_metadata_and_default_scale() {
        let m = meta(&[
            ("width", Value::from(2i32)),
            ("height", Value::from(1i32)),
            ("stride", Value::from(8i32)),
            ("format", Value::from(17i32)),
        ]);
        let img = parse_captured(vec![9u8; 8], &m).unwrap();
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.scale, 1.0);
        assert_eq!(img.format, PixelFormat::Rgba8888);
    }

    #[test]
    fn version_detection_prefers_screenshot3_and_falls_back_to_2() {
        assert_eq!(
            detect_version_from(|path| path == "/org/kde/KWin/ScreenShot3").unwrap(),
            ScreenShotVersion::V3
        );
        assert_eq!(
            detect_version_from(|_| true).unwrap(),
            ScreenShotVersion::V3
        );
        assert_eq!(
            detect_version_from(|path| path == "/org/kde/KWin/ScreenShot2").unwrap(),
            ScreenShotVersion::V2
        );
        assert!(matches!(
            detect_version_from(|_| false),
            Err(CaptureError::BackendUnavailable(_))
        ));
    }

    #[test]
    fn timeouts_and_error_mapping_match_cpp() {
        assert_eq!(method_timeout_ms("CaptureWorkspace"), 4_000);
        assert_eq!(method_timeout_ms("CaptureInteractive"), 60_000);
        assert_eq!(
            map_error_name("org.kde.KWin.ScreenShot3.Error.Cancelled", None),
            CaptureError::Cancelled
        );
        assert_eq!(
            map_error_name("org.kde.KWin.ScreenShot2.Error.Cancelled", None),
            CaptureError::Cancelled
        );
        assert_eq!(
            map_error_name("org.kde.KWin.Error.UserCancel", None),
            CaptureError::Cancelled
        );
        assert_eq!(
            map_error_name("org.kde.KWin.Error.Failed", Some("boom")),
            CaptureError::Dbus("org.kde.KWin.Error.Failed: boom".into())
        );
        assert_eq!(
            map_error_name("org.kde.KWin.Error.Failed", None),
            CaptureError::Dbus("org.kde.KWin.Error.Failed: sem detalhe".into())
        );
    }

    #[test]
    fn parse_captured_rejects_missing_metadata_or_short_buffer() {
        let missing = meta(&[("width", Value::from(64u32))]);
        assert!(matches!(
            parse_captured(vec![], &missing),
            Err(CaptureError::InvalidMetadata(_))
        ));

        let short = meta(&[
            ("width", Value::from(64u32)),
            ("height", Value::from(64u32)),
            ("stride", Value::from(256u32)),
            ("format", Value::from(16u32)),
        ]);
        assert!(matches!(
            parse_captured(vec![0u8; 100], &short),
            Err(CaptureError::InvalidPixelBuffer(_))
        ));

        let mut wrong_type = meta(&[
            ("width", Value::from(2u32)),
            ("height", Value::from(1u32)),
            ("stride", Value::from(8u32)),
            ("format", Value::from(16u32)),
            ("type", Value::Str("png".into())),
        ]);
        assert!(matches!(
            parse_captured(vec![0u8; 8], &wrong_type),
            Err(CaptureError::InvalidMetadata(_))
        ));
        wrong_type.insert("type".to_string(), Value::Str("raw".into()));
        assert!(parse_captured(vec![0u8; 8], &wrong_type).is_ok());
    }
}
