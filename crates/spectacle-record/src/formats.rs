//! Port of `VideoPlatform::extensionForFormat/formatForExtension/
//! formatForPath/formatSupportsAudio`, `VideoFormatModel` labels/order,
//! `VideoPlatformWayland::formatForEncoder/encoderForFormat` and audio gating.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use spectacle_domain::VideoFormat;

/// Encoder identifiers mirrored from `PipeWireBaseEncodedStream::Encoder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Encoder {
    #[default]
    NoEncoder,
    Vp9,
    H264Main,
    H264Baseline,
    Webp,
    Gif,
}

/// `VideoPlatformWayland::formatForEncoder`.
pub const fn format_for_encoder(encoder: Encoder) -> Option<VideoFormat> {
    match encoder {
        Encoder::NoEncoder => None,
        Encoder::Vp9 => Some(VideoFormat::WebmVp9),
        Encoder::H264Main | Encoder::H264Baseline => Some(VideoFormat::Mp4H264),
        Encoder::Webp => Some(VideoFormat::WebP),
        Encoder::Gif => Some(VideoFormat::Gif),
    }
}

/// `VideoPlatform::Format` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormats(u8);

impl BitOr for VideoFormats {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl BitOrAssign for VideoFormats {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

impl BitAnd for VideoFormats {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VideoFormats {
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs;
    }
}

impl VideoFormats {
    pub const NONE: Self = Self(0);
    pub const WEBM_VP9: Self = Self(1);
    pub const MP4_H264: Self = Self(1 << 1);
    pub const WEBP: Self = Self(1 << 2);
    pub const GIF: Self = Self(1 << 3);
    pub const ALL: Self = Self(0b1111);

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Supported formats derived from the backend's suggested encoders
/// (`VideoPlatformWayland::supportedFormats`).
pub fn formats_from_encoders(encoders: &[Encoder]) -> VideoFormats {
    let mut formats = VideoFormats::NONE;
    for encoder in encoders {
        if let Some(format) = format_for_encoder(*encoder) {
            formats = formats.union(format_flags(format));
        }
    }
    formats
}

pub const fn format_flags(format: VideoFormat) -> VideoFormats {
    match format {
        VideoFormat::WebmVp9 => VideoFormats::WEBM_VP9,
        VideoFormat::Mp4H264 => VideoFormats::MP4_H264,
        VideoFormat::WebP => VideoFormats::WEBP,
        VideoFormat::Gif => VideoFormats::GIF,
    }
}

/// `VideoPlatformWayland::encoderForFormat` (VP9; H264 prefers Main, then
/// Baseline; WebP; GIF; NoEncoder when not suggested).
pub fn encoder_for_format(format: Option<VideoFormat>, suggested: &[Encoder]) -> Encoder {
    let Some(format) = format else {
        return Encoder::NoEncoder;
    };
    let has = |encoder: Encoder| suggested.contains(&encoder);
    match format {
        VideoFormat::WebmVp9 if has(Encoder::Vp9) => Encoder::Vp9,
        VideoFormat::Mp4H264 if has(Encoder::H264Main) => Encoder::H264Main,
        VideoFormat::Mp4H264 if has(Encoder::H264Baseline) => Encoder::H264Baseline,
        VideoFormat::WebP if has(Encoder::Webp) => Encoder::Webp,
        VideoFormat::Gif if has(Encoder::Gif) => Encoder::Gif,
        _ => Encoder::NoEncoder,
    }
}

/// Backend format value (Q_FLAG bits) → `VideoFormat`; 0/invalid → `None`.
pub const fn format_from_bits(bits: i32) -> Option<VideoFormat> {
    match bits {
        1 => Some(VideoFormat::WebmVp9),
        2 => Some(VideoFormat::Mp4H264),
        4 => Some(VideoFormat::WebP),
        8 => Some(VideoFormat::Gif),
        _ => None,
    }
}

pub const fn format_bits(format: VideoFormat) -> i32 {
    format as i32
}

pub fn format_from_extension(extension: &str) -> Option<VideoFormat> {
    VideoFormat::for_extension(extension)
}

/// `VideoPlatform::formatForExtension` returning the QML/Q_FLAG bit value.
pub fn format_for_extension_bits(extension: &str) -> i32 {
    VideoFormat::for_extension(extension).map_or(0, format_bits)
}

/// `VideoPlatform::formatForPath` returning the QML/Q_FLAG bit value.
pub fn format_for_path_bits(path: &str) -> i32 {
    VideoFormat::for_path(path).map_or(0, format_bits)
}

/// `VideoPlatform::formatSupportsAudio(VideoPlatform::Format)` with bits.
pub const fn format_supports_audio_bits(bits: i32) -> bool {
    match format_from_bits(bits) {
        Some(format) => format.supports_audio(),
        None => false,
    }
}

/// `VideoPlatformWayland::startRecording`: uses the preferred format unless
/// an explicit output path has a recognized extension.
pub fn format_for_output(preferred: VideoFormat, output_path: Option<&str>) -> Option<VideoFormat> {
    match output_path {
        Some(path) => VideoFormat::for_path(path),
        None => Some(preferred),
    }
}

/// Port of `VideoFormatModel::setFormats` item ordering and labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormatItem {
    pub format: VideoFormat,
    pub bits: i32,
    pub label: &'static str,
    pub extension: &'static str,
}

pub const fn video_format_label(format: VideoFormat) -> &'static str {
    match format {
        VideoFormat::WebmVp9 => "WebM/VP9",
        VideoFormat::Mp4H264 => "MP4/H.264",
        VideoFormat::WebP => "Animated WebP (better than GIF)",
        VideoFormat::Gif => "GIF (compatible, but inefficient)",
    }
}

pub fn video_format_items(formats: VideoFormats) -> Vec<VideoFormatItem> {
    let mut items = Vec::new();
    for format in [
        VideoFormat::WebmVp9,
        VideoFormat::Mp4H264,
        VideoFormat::WebP,
        VideoFormat::Gif,
    ] {
        if formats.contains(format_flags(format)) {
            items.push(VideoFormatItem {
                format,
                bits: format_bits(format),
                label: video_format_label(format),
                extension: format.extension(),
            });
        }
    }
    items
}

/// Audio settings effectively sent to the recorder: WebM/MP4 only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecordingAudio {
    pub system_audio: bool,
    pub microphone: bool,
}

impl RecordingAudio {
    /// `VideoPlatformWayland::isRecordingAudio`.
    pub const fn is_recording(self) -> bool {
        self.system_audio || self.microphone
    }
}

/// Port of the audio gating in `VideoPlatformWayland::startRecording`:
/// settings stay stored but are not forwarded for formats without audio.
pub const fn audio_flags_for_format_bits(
    format_bits: i32,
    record_system_audio: bool,
    record_microphone: bool,
) -> RecordingAudio {
    if !format_supports_audio_bits(format_bits) {
        RecordingAudio {
            system_audio: false,
            microphone: false,
        }
    } else {
        RecordingAudio {
            system_audio: record_system_audio,
            microphone: record_microphone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_enum_values_match_qml_flags() {
        assert_eq!(format_bits(VideoFormat::WebmVp9), 1);
        assert_eq!(format_bits(VideoFormat::Mp4H264), 2);
        assert_eq!(format_bits(VideoFormat::WebP), 4);
        assert_eq!(format_bits(VideoFormat::Gif), 8);
        assert_eq!(VideoFormats::ALL.bits(), 15);
    }

    #[test]
    fn format_bits_round_trip_and_reject_invalid() {
        for format in [
            VideoFormat::WebmVp9,
            VideoFormat::Mp4H264,
            VideoFormat::WebP,
            VideoFormat::Gif,
        ] {
            assert_eq!(format_from_bits(format_bits(format)), Some(format));
        }
        assert_eq!(format_from_bits(0), None);
        assert_eq!(format_from_bits(3), None);
        assert_eq!(format_from_bits(16), None);
    }

    #[test]
    fn encoder_message_maps_formats() {
        assert_eq!(format_for_encoder(Encoder::Vp9), Some(VideoFormat::WebmVp9));
        assert_eq!(
            format_for_encoder(Encoder::H264Main),
            Some(VideoFormat::Mp4H264)
        );
        assert_eq!(
            format_for_encoder(Encoder::H264Baseline),
            Some(VideoFormat::Mp4H264)
        );
        assert_eq!(format_for_encoder(Encoder::Webp), Some(VideoFormat::WebP));
        assert_eq!(format_for_encoder(Encoder::Gif), Some(VideoFormat::Gif));
        assert_eq!(format_for_encoder(Encoder::NoEncoder), None);
    }

    #[test]
    fn supported_formats_derive_from_suggested_encoders() {
        assert_eq!(formats_from_encoders(&[]), VideoFormats::NONE);
        assert_eq!(
            formats_from_encoders(&[Encoder::Vp9, Encoder::Gif]).bits(),
            1 | 8
        );
        // Both H264 variants collapse into the MP4 format flag.
        assert_eq!(
            formats_from_encoders(&[Encoder::H264Main, Encoder::H264Baseline]).bits(),
            2
        );
        assert_eq!(
            formats_from_encoders(&[
                Encoder::Vp9,
                Encoder::H264Baseline,
                Encoder::Webp,
                Encoder::Gif,
            ])
            .bits(),
            15
        );
    }

    #[test]
    fn encoder_selection_prefers_h264_main_then_baseline() {
        let both = [Encoder::H264Main, Encoder::H264Baseline, Encoder::Vp9];
        assert_eq!(
            encoder_for_format(Some(VideoFormat::Mp4H264), &both),
            Encoder::H264Main
        );
        assert_eq!(
            encoder_for_format(Some(VideoFormat::Mp4H264), &[Encoder::H264Baseline]),
            Encoder::H264Baseline
        );
        assert_eq!(
            encoder_for_format(Some(VideoFormat::WebmVp9), &[Encoder::Vp9]),
            Encoder::Vp9
        );
        assert_eq!(
            encoder_for_format(Some(VideoFormat::WebP), &[Encoder::Webp]),
            Encoder::Webp
        );
        assert_eq!(
            encoder_for_format(Some(VideoFormat::Gif), &[Encoder::Gif]),
            Encoder::Gif
        );
    }

    #[test]
    fn encoder_selection_returns_no_encoder_when_unavailable() {
        assert_eq!(
            encoder_for_format(Some(VideoFormat::WebmVp9), &[Encoder::Gif]),
            Encoder::NoEncoder
        );
        assert_eq!(
            encoder_for_format(Some(VideoFormat::Mp4H264), &[Encoder::Vp9]),
            Encoder::NoEncoder
        );
        assert_eq!(
            encoder_for_format(None, &[Encoder::Vp9]),
            Encoder::NoEncoder
        );
    }

    #[test]
    fn format_from_path_and_extension_bits() {
        assert_eq!(format_for_path_bits("a.webm"), 1);
        assert_eq!(format_for_path_bits("a.MP4"), 2);
        assert_eq!(format_for_path_bits("a.webp"), 4);
        assert_eq!(format_for_path_bits("a.gif"), 8);
        assert_eq!(format_for_path_bits("a.png"), 0);
        assert_eq!(format_for_path_bits("no-extension"), 0);
        assert_eq!(format_for_extension_bits("GIF"), 8);
        assert_eq!(format_for_extension_bits("mkv"), 0);
    }

    #[test]
    fn audio_supported_only_for_webm_and_mp4() {
        assert!(format_supports_audio_bits(1));
        assert!(format_supports_audio_bits(2));
        assert!(!format_supports_audio_bits(4));
        assert!(!format_supports_audio_bits(8));
        assert!(!format_supports_audio_bits(0));
        assert!(!format_supports_audio_bits(3));
    }

    #[test]
    fn audio_flags_gated_by_format_support() {
        assert_eq!(
            audio_flags_for_format_bits(1, true, true),
            RecordingAudio {
                system_audio: true,
                microphone: true
            }
        );
        let disabled = audio_flags_for_format_bits(4, true, true);
        assert_eq!(disabled, RecordingAudio::default());
        assert!(!disabled.is_recording());
        assert!(audio_flags_for_format_bits(2, true, false).is_recording());
        assert!(!audio_flags_for_format_bits(2, false, false).is_recording());
    }

    #[test]
    fn output_format_uses_preferred_or_path_extension() {
        assert_eq!(
            format_for_output(VideoFormat::WebmVp9, None),
            Some(VideoFormat::WebmVp9)
        );
        assert_eq!(
            format_for_output(VideoFormat::WebmVp9, Some("/tmp/out.MP4")),
            Some(VideoFormat::Mp4H264)
        );
        assert_eq!(
            format_for_output(VideoFormat::WebmVp9, Some("/tmp/out.mkv")),
            None
        );
    }

    #[test]
    fn format_items_order_labels_and_filtering() {
        let items = video_format_items(VideoFormats::ALL);
        let bits: Vec<i32> = items.iter().map(|i| i.bits).collect();
        assert_eq!(bits, vec![1, 2, 4, 8]);
        assert_eq!(items[0].label, "WebM/VP9");
        assert_eq!(items[0].extension, "webm");
        assert_eq!(items[1].label, "MP4/H.264");
        assert_eq!(items[2].label, "Animated WebP (better than GIF)");
        assert_eq!(items[3].label, "GIF (compatible, but inefficient)");
        assert_eq!(items.len(), 4);
        let filtered = video_format_items(VideoFormats::WEBP | VideoFormats::MP4_H264);
        assert_eq!(
            filtered.iter().map(|i| i.bits).collect::<Vec<_>>(),
            vec![2, 4]
        );
        assert!(video_format_items(VideoFormats::NONE).is_empty());
    }
}
