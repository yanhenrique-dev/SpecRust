//! `queryWindowInfo` via zbus and screen/window selection rules from
//! `VideoPlatformWayland::selectAndRecord`.

use std::collections::HashMap;

use spectacle_record::RecordingMode;
use zbus::blocking::Connection;
use zbus::zvariant::Value;

use crate::error::RecordError;
use crate::types::{ScreenInfo, WindowInfo};

pub const KWIN_SERVICE: &str = "org.kde.KWin";
pub const KWIN_PATH: &str = "/KWin";
pub const KWIN_IFACE: &str = "org.kde.KWin";
pub const KWIN_USER_CANCEL: &str = "org.kde.KWin.Error.UserCancel";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowInfoError {
    Cancelled,
    Dbus(String),
}

impl std::fmt::Display for WindowInfoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => write!(f, "User canceled"),
            Self::Dbus(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for WindowInfoError {}

/// Abstract provider for tests and alternate D-Bus connections.
pub trait WindowInfoProvider {
    fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError>;
}

/// Blocking zbus client calling `org.kde.KWin.queryWindowInfo`.
#[derive(Clone)]
pub struct KWinWindowInfoClient {
    conn: Connection,
    destination: Option<String>,
}

impl KWinWindowInfoClient {
    pub fn connect() -> Result<Self, WindowInfoError> {
        let conn = Connection::session().map_err(|e| WindowInfoError::Dbus(e.to_string()))?;
        Ok(Self {
            conn,
            destination: Some(KWIN_SERVICE.to_string()),
        })
    }

    pub fn with_connection(conn: Connection) -> Self {
        Self {
            conn,
            destination: Some(KWIN_SERVICE.to_string()),
        }
    }

    /// P2P/no-destination constructor used by tests.
    pub fn with_p2p_connection(conn: Connection) -> Self {
        Self {
            conn,
            destination: None,
        }
    }

    pub fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
        let reply = match self.destination.as_deref() {
            Some(destination) => self.conn.call_method(
                Some(destination),
                KWIN_PATH,
                Some(KWIN_IFACE),
                "queryWindowInfo",
                &(),
            ),
            None => self.conn.call_method(
                None::<&str>,
                KWIN_PATH,
                Some(KWIN_IFACE),
                "queryWindowInfo",
                &(),
            ),
        }
        .map_err(map_query_error)?;
        let body = reply.body();
        let (map,): (HashMap<String, Value<'_>>,) = body
            .deserialize()
            .map_err(|e| WindowInfoError::Dbus(e.to_string()))?;
        Ok(parse_window_info(&map))
    }
}

impl WindowInfoProvider for KWinWindowInfoClient {
    fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
        KWinWindowInfoClient::query_window_info(self)
    }
}

fn map_query_error(error: zbus::Error) -> WindowInfoError {
    if let zbus::Error::MethodError(name, detail, _) = &error {
        if name.as_str() == KWIN_USER_CANCEL {
            return WindowInfoError::Cancelled;
        }
        return WindowInfoError::Dbus(
            detail
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| error.to_string()),
        );
    }
    WindowInfoError::Dbus(error.to_string())
}

fn meta_string(map: &HashMap<String, Value<'_>>, key: &str) -> Option<String> {
    match map.get(key)? {
        Value::Str(value) => Some(value.to_string()),
        _ => None,
    }
}

fn meta_i32(map: &HashMap<String, Value<'_>>, key: &str) -> Option<i32> {
    match map.get(key)? {
        Value::I32(value) => Some(*value),
        Value::U32(value) => i32::try_from(*value).ok(),
        Value::I64(value) => i32::try_from(*value).ok(),
        Value::U64(value) => i32::try_from(*value).ok(),
        Value::F64(value) => Some(*value as i32),
        _ => None,
    }
}

/// Parse the `a{sv}` map returned by `org.kde.KWin.queryWindowInfo`.
pub fn parse_window_info(map: &HashMap<String, Value<'_>>) -> WindowInfo {
    WindowInfo {
        uuid: meta_string(map, "uuid"),
        x: meta_i32(map, "x").unwrap_or(0),
        y: meta_i32(map, "y").unwrap_or(0),
        width: meta_i32(map, "width").unwrap_or(0),
        height: meta_i32(map, "height").unwrap_or(0),
        caption: meta_string(map, "caption"),
        desktop_file: meta_string(map, "desktopFile"),
    }
}

/// Select the screen containing `cursor_pos`; a null (0, 0) cursor falls back
/// to the center of the geometry returned by KWin (Wayland limitation).
pub fn select_screen(
    info: &WindowInfo,
    cursor_pos: (i32, i32),
    screens: &[ScreenInfo],
) -> Result<ScreenInfo, RecordError> {
    let position = if cursor_pos == (0, 0) {
        info.center()
    } else {
        cursor_pos
    };
    screens
        .iter()
        .find(|screen| screen.contains(position.0, position.1))
        .cloned()
        .ok_or(RecordError::NoScreenContainedCursor)
}

/// `selectAndRecord` window branch: the `uuid` must be non-empty.
pub fn select_window(info: WindowInfo) -> Result<WindowInfo, RecordError> {
    if info.uuid_value().is_empty() {
        return Err(RecordError::NoWindowFound);
    }
    Ok(info)
}

/// Resolved result of an interactive query.
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    Screen(ScreenInfo),
    Window(WindowInfo),
}

/// Resolve `queryWindowInfo` + screen/window selection for a recording mode.
pub fn query_selection(
    provider: &dyn WindowInfoProvider,
    mode: RecordingMode,
    cursor_pos: (i32, i32),
    screens: &[ScreenInfo],
) -> Result<Selection, RecordError> {
    let info = match provider.query_window_info() {
        Ok(info) => info,
        Err(WindowInfoError::Cancelled) => return Err(RecordError::Cancelled(mode)),
        Err(WindowInfoError::Dbus(message)) => {
            return Err(match mode {
                RecordingMode::Screen => RecordError::SelectScreenFailed(message),
                RecordingMode::Window => RecordError::SelectWindowFailed(message),
                RecordingMode::Region => RecordError::SelectWindowFailed(message),
            });
        }
    };
    match mode {
        RecordingMode::Screen => select_screen(&info, cursor_pos, screens).map(Selection::Screen),
        RecordingMode::Window => select_window(info).map(Selection::Window),
        RecordingMode::Region => Err(RecordError::SelectionNotSupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(entries: &[(&str, Value<'static>)]) -> HashMap<String, Value<'static>> {
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect()
    }

    fn screens() -> Vec<ScreenInfo> {
        vec![
            ScreenInfo {
                name: "HDMI-A-1".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                device_pixel_ratio: 1.0,
                output_index: 0,
            },
            ScreenInfo {
                name: "DP-1".into(),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
                device_pixel_ratio: 1.5,
                output_index: 1,
            },
        ]
    }

    fn window(uuid: Option<&str>, x: i32, y: i32, w: i32, h: i32) -> WindowInfo {
        WindowInfo {
            uuid: uuid.map(str::to_string),
            x,
            y,
            width: w,
            height: h,
            caption: Some("Janela".into()),
            desktop_file: Some("org.kde.dolphin".into()),
        }
    }

    #[test]
    fn parse_window_info_accepts_kwin_variant_types() {
        let parsed = parse_window_info(&map(&[
            ("uuid", Value::Str("{abc}".into())),
            ("x", Value::from(10i32)),
            ("y", Value::from(20u32)),
            ("width", Value::from(300i32)),
            ("height", Value::from(200.0f64)),
            ("caption", Value::Str("Título".into())),
            ("desktopFile", Value::Str("org.kde.dolphin".into())),
        ]));
        assert_eq!(parsed.uuid.as_deref(), Some("{abc}"));
        assert_eq!(
            (parsed.x, parsed.y, parsed.width, parsed.height),
            (10, 20, 300, 200)
        );
        assert_eq!(parsed.caption.as_deref(), Some("Título"));
        assert_eq!(parsed.desktop_file.as_deref(), Some("org.kde.dolphin"));
    }

    #[test]
    fn parse_window_info_defaults_missing_fields() {
        let parsed = parse_window_info(&map(&[("uuid", Value::Str("".into()))]));
        assert_eq!(parsed.width, 0);
        assert!(parsed.uuid_value().is_empty());
    }

    #[test]
    fn select_screen_uses_cursor_position() {
        let info = window(Some("{w}"), 0, 0, 100, 100);
        let selected = select_screen(&info, (2000, 500), &screens()).unwrap();
        assert_eq!(selected.name, "DP-1");
    }

    #[test]
    fn select_screen_null_cursor_falls_back_to_window_center() {
        let info = window(Some("{w}"), 2100, 200, 100, 100);
        let selected = select_screen(&info, (0, 0), &screens()).unwrap();
        assert_eq!(selected.name, "DP-1");
    }

    #[test]
    fn select_screen_fails_when_no_screen_contains_cursor() {
        let info = window(Some("{w}"), 0, 0, 100, 100);
        let err = select_screen(&info, (-50, 500), &screens()).unwrap_err();
        assert_eq!(err, RecordError::NoScreenContainedCursor);
        assert_eq!(
            err.to_string(),
            "Failed to select screen: No screen contained the mouse cursor position"
        );
    }

    #[test]
    fn select_window_requires_uuid() {
        let ok = select_window(window(Some("{w}"), 1, 2, 3, 4)).unwrap();
        assert_eq!(ok.uuid.as_deref(), Some("{w}"));
        let err = select_window(window(Some(""), 0, 0, 0, 0)).unwrap_err();
        assert_eq!(err, RecordError::NoWindowFound);
        let err = select_window(window(None, 0, 0, 0, 0)).unwrap_err();
        assert_eq!(err.to_string(), "Failed to select window: No window found");
    }

    struct FakeProvider(Result<WindowInfo, WindowInfoError>);

    impl WindowInfoProvider for FakeProvider {
        fn query_window_info(&self) -> Result<WindowInfo, WindowInfoError> {
            self.0.clone()
        }
    }

    #[test]
    fn query_selection_resolves_window_and_screen() {
        let provider = FakeProvider(Ok(window(Some("{w}"), 100, 100, 50, 50)));
        let selected =
            query_selection(&provider, RecordingMode::Window, (0, 0), &screens()).unwrap();
        assert!(matches!(selected, Selection::Window(ref w) if w.uuid_value() == "{w}"));

        let selected =
            query_selection(&provider, RecordingMode::Screen, (0, 0), &screens()).unwrap();
        assert!(matches!(selected, Selection::Screen(ref s) if s.name == "HDMI-A-1"));
    }

    #[test]
    fn query_selection_maps_cancel_and_errors_per_mode() {
        let cancelled = FakeProvider(Err(WindowInfoError::Cancelled));
        let err =
            query_selection(&cancelled, RecordingMode::Screen, (0, 0), &screens()).unwrap_err();
        assert_eq!(err.to_string(), "Screen recording canceled");
        let err =
            query_selection(&cancelled, RecordingMode::Window, (0, 0), &screens()).unwrap_err();
        assert_eq!(err.to_string(), "Window recording canceled");

        let failed = FakeProvider(Err(WindowInfoError::Dbus("KWin indisponível".into())));
        let err = query_selection(&failed, RecordingMode::Screen, (0, 0), &screens()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Failed to select screen: KWin indisponível"
        );
        let err = query_selection(&failed, RecordingMode::Window, (0, 0), &screens()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Failed to select window: KWin indisponível"
        );
    }

    #[test]
    fn query_selection_propagates_no_screen_and_no_window() {
        let empty = FakeProvider(Ok(window(Some(""), 0, 0, 0, 0)));
        assert_eq!(
            query_selection(&empty, RecordingMode::Window, (0, 0), &screens()).unwrap_err(),
            RecordError::NoWindowFound
        );
        let outside = FakeProvider(Ok(window(Some("{w}"), 0, 0, 100, 100)));
        assert_eq!(
            query_selection(&outside, RecordingMode::Screen, (9000, 9000), &screens()).unwrap_err(),
            RecordError::NoScreenContainedCursor
        );
    }
}
