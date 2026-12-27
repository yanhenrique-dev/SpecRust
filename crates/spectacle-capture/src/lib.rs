//! Platform-agnostic image capture contracts (port of ImagePlatform.h).
#![forbid(unsafe_code)]

pub mod composition;
pub mod orchestration;

use thiserror::Error;

pub use composition::SubGeometry;

/// QImage::Format values that can come from KWin metadata (Qt 6 enum numbers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// QImage::Format_RGB32 (4): native-endian 0xffRRGGBB; memory B,G,R,A on little-endian.
    Rgb32,
    /// QImage::Format_RGBX8888 (16): byte-ordered R,G,B,X.
    RgbX8888,
    /// QImage::Format_RGBA8888 (17): byte-ordered R,G,B,A.
    Rgba8888,
    /// QImage::Format_RGBA8888_Premultiplied (18): byte-ordered premultiplied R,G,B,A.
    Rgba8888Premultiplied,
    /// Any other QImage::Format value (kept raw; to_rgba8 returns UnsupportedFormat).
    Other(u32),
}

impl PixelFormat {
    pub const fn from_qimage_format(format: u32) -> Self {
        match format {
            4 => Self::Rgb32,
            16 => Self::RgbX8888,
            17 => Self::Rgba8888,
            18 => Self::Rgba8888Premultiplied,
            other => Self::Other(other),
        }
    }

    pub const fn qimage_format(self) -> u32 {
        match self {
            Self::Rgb32 => 4,
            Self::RgbX8888 => 16,
            Self::Rgba8888 => 17,
            Self::Rgba8888Premultiplied => 18,
            Self::Other(value) => value,
        }
    }

    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Other(_) => 0,
            _ => 4,
        }
    }
}

/// KWin ScreenShot3 InteractiveKind (also accepted by ScreenShot2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractiveKind {
    Window = 0,
    Screen = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl CaptureArea {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureOptions {
    pub include_cursor: bool,
    pub include_decorations: bool,
    pub include_shadow: bool,
    pub native_size: bool,
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self {
            include_cursor: false,
            include_decorations: true,
            include_shadow: true,
            native_size: true,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CaptureError {
    #[error("capture backend unavailable: {0}")]
    BackendUnavailable(String),
    #[error("D-Bus error: {0}")]
    Dbus(String),
    #[error("capture cancelled by user")]
    Cancelled,
    #[error("invalid capture metadata: {0}")]
    InvalidMetadata(String),
    #[error("unsupported pixel format: {0}")]
    UnsupportedFormat(u32),
    #[error("invalid pixel buffer: {0}")]
    InvalidPixelBuffer(String),
    #[error("capture failed: {0}")]
    CaptureFailed(String),
    #[error("I/O error: {0}")]
    Io(String),
}

/// Captured image: raw pixel bytes + metadata extracted from the backend.
#[derive(Debug, Clone, PartialEq)]
pub struct CapturedImage {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: PixelFormat,
    pub scale: f64,
    pub capture_type: Option<String>,
    pub screen: Option<String>,
    pub caption: Option<String>,
    /// Logical position (ImageMetaData::logicalX/Y) after screen mapping.
    pub logical_x: f64,
    pub logical_y: f64,
    /// Multi-monitor sub-geometry metadata (combinedImage); empty for single screen.
    pub sub_geometries: Vec<SubGeometry>,
}

impl CapturedImage {
    /// Basic consistency checks mirroring what Spectacle validates when reading
    /// KWin's fd + metadata.
    pub fn validate(&self) -> Result<(), CaptureError> {
        if self.width == 0 || self.height == 0 {
            return Err(CaptureError::InvalidMetadata(format!(
                "dimensoes invalidas {}x{}",
                self.width, self.height
            )));
        }
        let expected_row = self.width as usize * 4;
        if (self.stride as usize) < expected_row {
            return Err(CaptureError::InvalidMetadata(format!(
                "stride {} menor que width*4 {}",
                self.stride, expected_row
            )));
        }
        let needed = self.stride as usize * self.height as usize;
        if self.data.len() < needed {
            return Err(CaptureError::InvalidPixelBuffer(format!(
                "buffer tem {} bytes, esperado >= {}",
                self.data.len(),
                needed
            )));
        }
        if self.scale <= 0.0 || !self.scale.is_finite() {
            return Err(CaptureError::InvalidMetadata(format!(
                "scale invalido: {}",
                self.scale
            )));
        }
        Ok(())
    }

    /// Convert the raw buffer to tightly packed RGBA8 (width * height * 4).
    /// Handles stride padding and the four Qt 32-bit formats used by KWin.
    pub fn to_rgba8(&self) -> Result<Vec<u8>, CaptureError> {
        self.validate()?;
        if let PixelFormat::Other(raw) = self.format {
            return Err(CaptureError::UnsupportedFormat(raw));
        }
        let width = self.width as usize;
        let height = self.height as usize;
        let stride = self.stride as usize;
        let mut out = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let row = &self.data[y * stride..y * stride + width * 4];
            match self.format {
                PixelFormat::Rgb32 => {
                    // Little-endian Format_RGB32 memory layout is B,G,R,A(0xff).
                    for px in row.as_chunks::<4>().0 {
                        out.extend_from_slice(&[px[2], px[1], px[0], 255]);
                    }
                }
                PixelFormat::RgbX8888 => {
                    for px in row.as_chunks::<4>().0 {
                        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                }
                PixelFormat::Rgba8888 => {
                    out.extend_from_slice(row);
                }
                PixelFormat::Rgba8888Premultiplied => {
                    for px in row.as_chunks::<4>().0 {
                        let a = px[3] as u32;
                        if a == 0 {
                            out.extend_from_slice(&[0, 0, 0, 0]);
                        } else if a == 255 {
                            out.extend_from_slice(px);
                        } else {
                            let un =
                                |c: u8| -> u8 { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
                            out.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), px[3]]);
                        }
                    }
                }
                PixelFormat::Other(_) => unreachable!(),
            }
        }
        Ok(out)
    }
}

/// Backend contract mirroring the KWin-facing part of ImagePlatform.
/// Mode orchestration (delay, cancel, region overlay, multi-monitor composition)
/// lives in spectacle-capture orchestration and the app actor.
pub trait CaptureBackend: Send + Sync {
    fn backend_name(&self) -> &'static str;

    fn capture_workspace(&self, options: &CaptureOptions) -> Result<CapturedImage, CaptureError>;

    fn capture_active_screen(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError>;

    fn capture_screen(
        &self,
        screen: &str,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError>;

    fn capture_active_window(
        &self,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError>;

    fn capture_interactive(
        &self,
        kind: InteractiveKind,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError>;

    fn capture_area(
        &self,
        area: CaptureArea,
        options: &CaptureOptions,
    ) -> Result<CapturedImage, CaptureError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(
        format: PixelFormat,
        width: u32,
        height: u32,
        stride: u32,
        data: Vec<u8>,
    ) -> CapturedImage {
        CapturedImage {
            data,
            width,
            height,
            stride,
            format,
            scale: 1.0,
            capture_type: Some("raw".into()),
            screen: None,
            caption: None,
            logical_x: 0.0,
            logical_y: 0.0,
            sub_geometries: Vec::new(),
        }
    }

    #[test]
    fn pixel_format_maps_qimage_values() {
        assert_eq!(PixelFormat::from_qimage_format(4), PixelFormat::Rgb32);
        assert_eq!(PixelFormat::from_qimage_format(16), PixelFormat::RgbX8888);
        assert_eq!(PixelFormat::from_qimage_format(17), PixelFormat::Rgba8888);
        assert_eq!(
            PixelFormat::from_qimage_format(18),
            PixelFormat::Rgba8888Premultiplied
        );
        assert_eq!(PixelFormat::from_qimage_format(24), PixelFormat::Other(24));
        assert_eq!(PixelFormat::Other(24).qimage_format(), 24);
        assert_eq!(PixelFormat::RgbX8888.bytes_per_pixel(), 4);
        assert_eq!(PixelFormat::Other(24).bytes_per_pixel(), 0);
    }

    #[test]
    fn rgbx8888_and_rgba8888_convert_to_rgba8() {
        // 2x1 pixels, stride 12 (4 bytes padding) for RGBX.
        let raw = vec![10, 20, 30, 0, 40, 50, 60, 0, 99, 99, 99, 99];
        let img = image(PixelFormat::RgbX8888, 2, 1, 12, raw);
        assert_eq!(img.validate(), Ok(()));
        assert_eq!(
            img.to_rgba8().unwrap(),
            vec![10, 20, 30, 255, 40, 50, 60, 255]
        );

        let img2 = image(PixelFormat::Rgba8888, 1, 1, 4, vec![1, 2, 3, 4]);
        assert_eq!(img2.to_rgba8().unwrap(), vec![1, 2, 3, 4]);
    }

    #[test]
    fn rgb32_swaps_red_and_blue_on_little_endian() {
        // Format_RGB32 native 0xffRRGGBB => memory B,G,R,A = 30,20,10,255 => RGBA 10,20,30,255.
        let img = image(PixelFormat::Rgb32, 1, 1, 4, vec![30, 20, 10, 255]);
        assert_eq!(img.to_rgba8().unwrap(), vec![10, 20, 30, 255]);
    }

    #[test]
    fn premultiplied_rgba_is_unpremultiplied() {
        // alpha 128, premultiplied rgb (64, 32, 0) => unpremultiplied approx (128, 64, 0, 128).
        let img = image(
            PixelFormat::Rgba8888Premultiplied,
            1,
            1,
            4,
            vec![64, 32, 0, 128],
        );
        assert_eq!(img.to_rgba8().unwrap(), vec![128, 64, 0, 128]);
        let transparent = image(
            PixelFormat::Rgba8888Premultiplied,
            1,
            1,
            4,
            vec![10, 20, 30, 0],
        );
        assert_eq!(transparent.to_rgba8().unwrap(), vec![0, 0, 0, 0]);
        let opaque = image(
            PixelFormat::Rgba8888Premultiplied,
            1,
            1,
            4,
            vec![10, 20, 30, 255],
        );
        assert_eq!(opaque.to_rgba8().unwrap(), vec![10, 20, 30, 255]);
    }

    #[test]
    fn validate_rejects_bad_metadata_and_buffers() {
        let zero = image(PixelFormat::RgbX8888, 0, 10, 0, vec![]);
        assert!(matches!(
            zero.validate(),
            Err(CaptureError::InvalidMetadata(_))
        ));
        let short_stride = image(PixelFormat::RgbX8888, 4, 1, 8, vec![0; 8]);
        assert!(matches!(
            short_stride.validate(),
            Err(CaptureError::InvalidMetadata(_))
        ));
        let short_data = image(PixelFormat::RgbX8888, 2, 2, 8, vec![0; 12]);
        assert!(matches!(
            short_data.validate(),
            Err(CaptureError::InvalidPixelBuffer(_))
        ));
        let mut bad_scale = image(PixelFormat::RgbX8888, 1, 1, 4, vec![0; 4]);
        bad_scale.scale = 0.0;
        assert!(matches!(
            bad_scale.validate(),
            Err(CaptureError::InvalidMetadata(_))
        ));
        let other = image(PixelFormat::Other(24), 1, 1, 4, vec![0; 8]);
        assert_eq!(other.validate(), Ok(()));
        assert_eq!(other.to_rgba8(), Err(CaptureError::UnsupportedFormat(24)));
    }
}
