//! Shared request/geometry types for the recording backend.

use std::path::PathBuf;

use spectacle_domain::geometry::RectF;
use spectacle_record::VideoFormat;

/// `Screencasting::CursorMode` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum CursorMode {
    Hidden = 1,
    Embedded = 2,
    Metadata = 4,
}

impl CursorMode {
    pub const fn from_include_pointer(include_pointer: bool) -> Self {
        if include_pointer {
            Self::Embedded
        } else {
            Self::Hidden
        }
    }

    pub const fn wire_value(self) -> u32 {
        self as u32
    }
}

/// Integer rectangle (QRect) for screens/windows/regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub const fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.right() && py < self.bottom()
    }

    pub fn to_rect_f(&self) -> RectF {
        RectF::new(
            self.x as f64,
            self.y as f64,
            self.width as f64,
            self.height as f64,
        )
    }
}

/// `VideoPlatformWayland.cpp` region rounding (REC-13) from QRectF:
/// x=ceil, y=ceil, w=max(1, floor(right)-x), h=max(1, floor(bottom)-y).
pub fn round_region(rect: RectF) -> Rect {
    let x = rect.x.ceil() as i32;
    let y = rect.y.ceil() as i32;
    let width = ((rect.right().floor() as i32) - x).max(1);
    let height = ((rect.bottom().floor() as i32) - y).max(1);
    Rect::new(x, y, width, height)
}

/// `QSize{w, h} * scaling` (qRound) followed by `frameBytes` for the budget.
pub fn frame_bytes_for_region(rect: Rect, scaling: f64) -> u64 {
    let scaling = if scaling.is_finite() && scaling > 0.0 {
        scaling
    } else {
        1.0
    };
    let width = (rect.width.max(0) as f64 * scaling).round() as i32;
    let height = (rect.height.max(0) as f64 * scaling).round() as i32;
    spectacle_record::frame_bytes(width, height)
}

/// Screen geometry mirroring `QScreen` fields needed by recording.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub device_pixel_ratio: f64,
    /// Index in the backend's `wl_output` list / stream_output target.
    pub output_index: usize,
}

impl ScreenInfo {
    pub const fn geometry(&self) -> Rect {
        Rect::new(self.x, self.y, self.width, self.height)
    }

    pub fn geometry_f(&self) -> RectF {
        self.geometry().to_rect_f()
    }

    pub const fn contains(&self, px: i32, py: i32) -> bool {
        self.geometry().contains(px, py)
    }

    pub fn scaled_size(&self) -> (i32, i32) {
        let dpr = if self.device_pixel_ratio.is_finite() && self.device_pixel_ratio > 0.0 {
            self.device_pixel_ratio
        } else {
            1.0
        };
        (
            (self.width as f64 * dpr).round() as i32,
            (self.height as f64 * dpr).round() as i32,
        )
    }
}

/// `queryWindowInfo` reply / window geometry from KWin.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WindowInfo {
    pub uuid: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub caption: Option<String>,
    pub desktop_file: Option<String>,
}

impl WindowInfo {
    pub const fn geometry(&self) -> Rect {
        Rect::new(self.x, self.y, self.width, self.height)
    }

    pub const fn center(&self) -> (i32, i32) {
        (
            self.x.saturating_add(self.width / 2),
            self.y.saturating_add(self.height / 2),
        )
    }

    pub fn uuid_value(&self) -> &str {
        self.uuid.as_deref().unwrap_or("")
    }
}

/// Optional per-mode data (mirrors `QVariantMap options` in C++).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RecordOptions {
    pub screen: Option<ScreenInfo>,
    pub window: Option<WindowInfo>,
    pub region: Option<RectF>,
}

/// Request passed to `startRecording`.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordRequest {
    pub mode: spectacle_record::RecordingMode,
    pub output_path: PathBuf,
    pub options: RecordOptions,
    pub include_pointer: bool,
    pub preferred_format: VideoFormat,
    pub record_system_audio: bool,
    pub record_microphone: bool,
    pub available_memory_bytes: Option<u64>,
    /// Desktop file name of Spectacle itself, used to skip minimizing own
    /// windows when recording a Spectacle window (REC-08/REC-10).
    pub own_desktop_file: Option<String>,
}

impl RecordRequest {
    pub fn new(
        mode: spectacle_record::RecordingMode,
        output_path: impl Into<PathBuf>,
        preferred_format: VideoFormat,
    ) -> Self {
        Self {
            mode,
            output_path: output_path.into(),
            options: RecordOptions::default(),
            include_pointer: false,
            preferred_format,
            record_system_audio: false,
            record_microphone: false,
            available_memory_bytes: None,
            own_desktop_file: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_mode_matches_protocol_pointer_values() {
        assert_eq!(CursorMode::Hidden.wire_value(), 1);
        assert_eq!(CursorMode::Embedded.wire_value(), 2);
        assert_eq!(CursorMode::Metadata.wire_value(), 4);
        assert_eq!(CursorMode::from_include_pointer(true), CursorMode::Embedded);
        assert_eq!(CursorMode::from_include_pointer(false), CursorMode::Hidden);
    }

    #[test]
    fn rect_basics_match_qrectf_contains() {
        let rect = Rect::new(10, 20, 100, 50);
        assert!(rect.contains(10, 20));
        assert!(rect.contains(109, 69));
        assert!(!rect.contains(110, 69));
        assert!(!rect.contains(10, 70));
        assert!(!rect.is_empty());
        assert!(Rect::new(0, 0, 0, 10).is_empty());
        assert!(Rect::new(0, 0, 10, -1).is_empty());
    }

    #[test]
    fn region_rounding_matches_cpp_ceil_floor_rules() {
        // x=ceil, y=ceil, w=max(1, floor(right)-x), h=max(1, floor(bottom)-y)
        let rounded = round_region(RectF::new(10.2, 20.7, 100.0, 50.0));
        // bottom=70.7 -> floor 70; y=ceil(20.7)=21 => height=49.
        assert_eq!(rounded, Rect::new(11, 21, 99, 49));
        let tiny = round_region(RectF::new(10.2, 20.2, 0.1, 0.1));
        assert_eq!(tiny, Rect::new(11, 21, 1, 1));
    }

    #[test]
    fn region_frame_bytes_apply_dpr_rounding() {
        let rect = Rect::new(0, 0, 100, 50);
        assert_eq!(frame_bytes_for_region(rect, 1.0), 100 * 50 * 4);
        assert_eq!(frame_bytes_for_region(rect, 1.5), 150 * 75 * 4);
        assert_eq!(frame_bytes_for_region(rect, 0.0), 100 * 50 * 4);
    }

    #[test]
    fn screen_contains_geometry_and_scaled_size() {
        let screen = ScreenInfo {
            name: "HDMI-A-1".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            device_pixel_ratio: 1.5,
            output_index: 0,
        };
        assert!(screen.contains(0, 0));
        assert!(screen.contains(1919, 1079));
        assert!(!screen.contains(1920, 1079));
        assert_eq!(screen.scaled_size(), (2880, 1620));
    }

    #[test]
    fn window_center_uses_integer_division() {
        let window = WindowInfo {
            uuid: Some("abc".into()),
            x: 100,
            y: 50,
            width: 201,
            height: 101,
            caption: Some("Janela".into()),
            desktop_file: None,
        };
        assert_eq!(window.center(), (200, 100));
        assert_eq!(window.geometry(), Rect::new(100, 50, 201, 101));
    }
}
