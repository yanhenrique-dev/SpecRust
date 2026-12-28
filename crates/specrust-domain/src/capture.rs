//! Capture and recording enums mirrored from:
//! - `src/Platforms/ImagePlatform.h`
//! - `src/Platforms/VideoPlatform.h`
//! - `src/CaptureModeModel.h`
//! - `src/VideoFormatModel.cpp`

/// `CaptureModeModel::CaptureMode` (values preserved for config compatibility).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CaptureMode {
    RectangularRegion = 0,
    AllScreens = 1,
    AllScreensScaled = 2,
    CurrentScreen = 3,
    ActiveWindow = 4,
    WindowUnderCursor = 5,
    FullScreen = 6,
}

/// `ImagePlatform::GrabMode` flags (values preserved).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum GrabMode {
    AllScreens = 0b0000001,
    CurrentScreen = 0b0000010,
    ActiveWindow = 0b0000100,
    WindowUnderCursor = 0b0001000,
    TransientWithParent = 0b0010000,
    AllScreensScaled = 0b0100000,
    PerScreenImageNative = 0b1000000,
}

/// `ImagePlatform::ShutterMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ShutterMode {
    Immediate = 0x01,
    OnClick = 0x02,
}

/// `VideoPlatform::RecordingMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RecordingMode {
    Screen = 0b001,
    Window = 0b010,
    Region = 0b100,
}

/// `VideoPlatform::RecordingState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RecordingState {
    #[default]
    NotRecording,
    Recording,
    Rendering,
    Finished,
}

/// `VideoPlatform::Format` (values preserved for config compatibility).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum VideoFormat {
    #[default]
    WebmVp9 = 1,
    Mp4H264 = 1 << 1,
    WebP = 1 << 2,
    Gif = 1 << 3,
}

impl VideoFormat {
    /// `VideoPlatform::DefaultFormat`.
    pub const DEFAULT: Self = Self::WebmVp9;

    /// `VideoPlatform::extensionForFormat`.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::WebmVp9 => "webm",
            Self::Mp4H264 => "mp4",
            Self::WebP => "webp",
            Self::Gif => "gif",
        }
    }

    /// `VideoPlatform::formatForExtension` (case-insensitive).
    pub fn for_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "webm" => Some(Self::WebmVp9),
            "mp4" => Some(Self::Mp4H264),
            "webp" => Some(Self::WebP),
            "gif" => Some(Self::Gif),
            _ => None,
        }
    }

    /// `VideoPlatform::formatForPath`.
    pub fn for_path(path: &str) -> Option<Self> {
        let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        Self::for_extension(ext)
    }

    /// `VideoPlatform::formatSupportsAudio`.
    pub const fn supports_audio(self) -> bool {
        matches!(self, Self::WebmVp9 | Self::Mp4H264)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_mode_values_match_qml_enum() {
        assert_eq!(CaptureMode::RectangularRegion as u8, 0);
        assert_eq!(CaptureMode::AllScreens as u8, 1);
        assert_eq!(CaptureMode::AllScreensScaled as u8, 2);
        assert_eq!(CaptureMode::CurrentScreen as u8, 3);
        assert_eq!(CaptureMode::ActiveWindow as u8, 4);
        assert_eq!(CaptureMode::WindowUnderCursor as u8, 5);
        assert_eq!(CaptureMode::FullScreen as u8, 6);
    }

    #[test]
    fn video_format_round_trips_extension_and_audio() {
        for (fmt, ext, audio) in [
            (VideoFormat::WebmVp9, "webm", true),
            (VideoFormat::Mp4H264, "mp4", true),
            (VideoFormat::WebP, "webp", false),
            (VideoFormat::Gif, "gif", false),
        ] {
            assert_eq!(fmt.extension(), ext);
            assert_eq!(VideoFormat::for_extension(ext), Some(fmt));
            assert_eq!(VideoFormat::for_extension(&ext.to_uppercase()), Some(fmt));
            assert_eq!(fmt.supports_audio(), audio);
        }
        assert_eq!(VideoFormat::for_extension("mkv"), None);
        assert_eq!(VideoFormat::DEFAULT, VideoFormat::WebmVp9);
        assert_eq!(
            VideoFormat::for_path("Screencast_1.MP4"),
            Some(VideoFormat::Mp4H264)
        );
        assert_eq!(VideoFormat::for_path("sem_extensao"), None);
    }
}
