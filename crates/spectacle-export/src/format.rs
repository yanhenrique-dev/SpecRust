//! Image format/quality rules and suffix resolution ported from
//! `ExportManager::Private::imageFileSuffix`, `writeImage` and the C++
//! format list (`ImageSaveOptionsPage.cpp` + `QImageWriter`).

use std::path::Path;

/// `Settings::imageCompressionQuality` default.
pub const DEFAULT_IMAGE_QUALITY: u32 = 90;
/// `ExportManager::writeImage` fixes PNG compression at 50 (QTBUG-43618).
pub const PNG_COMPRESSION: i32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
    Avif,
    Jxl,
    Gif,
    Tiff,
    Bmp,
    Ico,
    Svg,
    Exr,
}

impl ImageFormat {
    /// Recognize names/extensions from the config (`preferredImageFormat`) or
    /// file paths, case-insensitively.
    pub fn from_name(name: &str) -> Option<Self> {
        match name
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" | "jpe" | "jfif" => Some(Self::Jpeg),
            "webp" => Some(Self::WebP),
            "avif" => Some(Self::Avif),
            "jxl" => Some(Self::Jxl),
            "gif" => Some(Self::Gif),
            "tif" | "tiff" => Some(Self::Tiff),
            "bmp" => Some(Self::Bmp),
            "ico" => Some(Self::Ico),
            "svg" => Some(Self::Svg),
            "exr" => Some(Self::Exr),
            _ => None,
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        Self::from_name(ext)
    }

    /// `QImageWriter` format name (basically the file extension).
    pub const fn qt_format(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::WebP => "webp",
            Self::Avif => "avif",
            Self::Jxl => "jxl",
            Self::Gif => "gif",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
            Self::Ico => "ico",
            Self::Svg => "svg",
            Self::Exr => "exr",
        }
    }

    /// Suffix preferred by `QMimeDatabase` for this format (Qt 6.12).
    pub const fn preferred_extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Avif => "avif",
            Self::Jxl => "jxl",
            Self::Gif => "gif",
            Self::Tiff => "tif",
            Self::Bmp => "bmp",
            Self::Ico => "ico",
            Self::Svg => "svg",
            Self::Exr => "exr",
        }
    }

    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
            Self::Avif => "image/avif",
            Self::Jxl => "image/jxl",
            Self::Gif => "image/gif",
            Self::Tiff => "image/tiff",
            Self::Bmp => "image/bmp",
            Self::Ico => "image/vnd.microsoft.icon",
            Self::Svg => "image/svg+xml",
            Self::Exr => "image/x-exr",
        }
    }

    /// Formats without a `Quality` writer option (`PNG`/`EXR` explicitly in
    /// `getFormatsWithoutQuality`, plus non-lossy/unsupported ones).
    pub const fn supports_quality(self) -> bool {
        matches!(self, Self::Jpeg | Self::WebP | Self::Avif | Self::Jxl)
    }

    pub const fn is_lossless(self) -> bool {
        !self.supports_quality()
    }
}

/// Preferred suffix mapping of `QMimeDatabase::preferredSuffix()` for the
/// formats Spectacle can write/export (probed against Qt 6.12.1). Returns
/// `None` for unknown extensions (mime `application/octet-stream`), which
/// makes `image_file_suffix` fall back to the preferred image format.
pub fn canonical_suffix(extension: &str) -> Option<&'static str> {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("png"),
        "jpg" | "jpeg" | "jpe" | "jfif" => Some("jpg"),
        "webp" => Some("webp"),
        "avif" => Some("avif"),
        "jxl" => Some("jxl"),
        "gif" => Some("gif"),
        "tif" | "tiff" => Some("tif"),
        "bmp" => Some("bmp"),
        "ico" => Some("ico"),
        "svg" => Some("svg"),
        "exr" => Some("exr"),
        "ppm" => Some("ppm"),
        "pgm" => Some("pgm"),
        "pnm" => Some("pnm"),
        "heic" | "heif" => Some("heic"),
        _ => None,
    }
}

/// `ExportManager::Private::imageFileSuffix`: suffix derived from the URL
/// extension via MIME, falling back to `preferredImageFormat` lowercased.
pub fn image_file_suffix(path: &Path, preferred_format: &str) -> String {
    if let Some(ext) = path.extension().and_then(|e| e.to_str())
        && let Some(suffix) = canonical_suffix(ext)
    {
        return suffix.to_string();
    }
    preferred_format
        .trim_start_matches('.')
        .to_ascii_lowercase()
}

/// `canonicalPreferredFormat` in `exportImage`: e.g. `"jpeg"` → `"jpg"`.
pub fn canonical_preferred_format(preferred_format: &str) -> String {
    let lower = preferred_format
        .trim_start_matches('.')
        .to_ascii_lowercase();
    canonical_suffix(&lower)
        .map(str::to_string)
        .unwrap_or(lower)
}

/// True when clipboard encoding can reuse the bytes just written by Save
/// (`saveFormat == preferredFormat || saveFormat == canonicalPreferredFormat`).
pub fn can_share_encoded_data(save_suffix: &str, preferred_format: &str) -> bool {
    let preferred = preferred_format
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let canonical = canonical_preferred_format(&preferred);
    save_suffix.eq_ignore_ascii_case(&preferred) || save_suffix.eq_ignore_ascii_case(&canonical)
}

/// Quality passed to `QImageWriter` for lossy formats (clamped 0–100).
pub fn writer_quality(format: &str, configured_quality: u32) -> Option<u32> {
    let format = ImageFormat::from_name(format)?;
    format
        .supports_quality()
        .then_some(configured_quality.min(100))
}

/// Compression passed to `QImageWriter` (PNG fixed at 50; other formats use
/// their defaults unless quality applies).
pub fn writer_compression(format: &str) -> Option<i32> {
    let format = ImageFormat::from_name(format)?;
    (format == ImageFormat::Png).then_some(PNG_COMPRESSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn format_metadata_matches_qt_mime_probe() {
        for (fmt, ext, mime, quality) in [
            (ImageFormat::Png, "png", "image/png", false),
            (ImageFormat::Jpeg, "jpg", "image/jpeg", true),
            (ImageFormat::WebP, "webp", "image/webp", true),
            (ImageFormat::Avif, "avif", "image/avif", true),
            (ImageFormat::Jxl, "jxl", "image/jxl", true),
            (ImageFormat::Gif, "gif", "image/gif", false),
            (ImageFormat::Tiff, "tif", "image/tiff", false),
            (ImageFormat::Bmp, "bmp", "image/bmp", false),
        ] {
            assert_eq!(fmt.preferred_extension(), ext);
            assert_eq!(fmt.mime_type(), mime);
            assert_eq!(fmt.supports_quality(), quality);
            assert_eq!(fmt.is_lossless(), !quality);
            assert_eq!(
                ImageFormat::from_path(&PathBuf::from(format!("a.{ext}"))),
                Some(fmt)
            );
        }
        assert_eq!(ImageFormat::from_name("JPEG"), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::from_name("jpg"), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::from_name("exr"), Some(ImageFormat::Exr));
        assert_eq!(ImageFormat::from_name("xyz"), None);
    }

    #[test]
    fn image_file_suffix_matches_qmimedatabase_rules() {
        let suffix = |name: &str| image_file_suffix(&PathBuf::from(name), "png");
        assert_eq!(suffix("a.png"), "png");
        assert_eq!(suffix("a.PNG"), "png");
        assert_eq!(suffix("a.jpeg"), "jpg");
        assert_eq!(suffix("a.jpg"), "jpg");
        assert_eq!(suffix("a.webp"), "webp");
        assert_eq!(suffix("a.avif"), "avif");
        assert_eq!(suffix("a.jxl"), "jxl");
        assert_eq!(suffix("a.tiff"), "tif");
        assert_eq!(suffix("noext"), "png");
        assert_eq!(suffix("a."), "png");
        assert_eq!(suffix("a.xyz"), "png");
        assert_eq!(image_file_suffix(&PathBuf::from("noext"), "JPEG"), "jpeg");
        // Path with directory dots and no file extension.
        assert_eq!(suffix("dir.v1/Screenshot"), "png");
    }

    #[test]
    fn canonical_preferred_and_shared_data_follow_cpp() {
        assert_eq!(canonical_preferred_format("jpeg"), "jpg");
        assert_eq!(canonical_preferred_format("JPG"), "jpg");
        assert_eq!(canonical_preferred_format("png"), "png");
        assert_eq!(canonical_preferred_format("webp"), "webp");
        assert!(can_share_encoded_data("jpg", "jpeg"));
        assert!(can_share_encoded_data("jpg", "jpg"));
        assert!(can_share_encoded_data("png", "png"));
        assert!(!can_share_encoded_data("webp", "png"));
        assert!(!can_share_encoded_data("png", "jpeg"));
    }

    #[test]
    fn quality_and_compression_rules() {
        assert_eq!(writer_quality("png", 90), None);
        assert_eq!(writer_quality("exr", 90), None);
        assert_eq!(writer_quality("jpeg", 90), Some(90));
        assert_eq!(writer_quality("webp", 150), Some(100));
        assert_eq!(writer_quality("avif", 0), Some(0));
        assert_eq!(writer_quality("jxl", 75), Some(75));
        assert_eq!(writer_compression("png"), Some(PNG_COMPRESSION));
        assert_eq!(writer_compression("jpeg"), None);
        assert_eq!(writer_compression("unknown"), None);
    }
}
