//! Multi-monitor image composition (port of ImagePlatformKWin.cpp combinedImage
//! + ExportManager.cpp scaledImageFromSubGeometry decision).
#![forbid(unsafe_code)]

use spectacle_domain::geometry::RectF;

use crate::{CaptureError, CapturedImage};

/// Metadata equivalent to ImageMetaData::SubGeometryPropertyMap: logical rect
/// (x, y, width, height) + device pixel ratio of one captured screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubGeometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub dpr: f64,
}

impl SubGeometry {
    pub fn to_rect(&self) -> RectF {
        RectF::new(self.x, self.y, self.width, self.height)
    }
}

/// One captured screen ready to be combined: raw pixels + logical position/dpr.
#[derive(Debug, Clone)]
pub struct ScreenCapture {
    pub image: CapturedImage,
    pub logical_x: f64,
    pub logical_y: f64,
    pub dpr: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComposedImage {
    /// RGBA8; premultiplied when `premultiplied` is true (multi-screen), straight
    /// for the single-screen fast path.
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub dpr: f64,
    pub logical_x: f64,
    pub logical_y: f64,
    /// Empty when only one screen was supplied (matches C++ early return).
    pub sub_geometries: Vec<SubGeometry>,
    pub premultiplied: bool,
}

impl ComposedImage {
    /// Convert premultiplied RGBA to straight RGBA8 (for encoders/clipboard).
    pub fn to_straight_rgba8(&self) -> Vec<u8> {
        if !self.premultiplied {
            return self.data.clone();
        }
        unpremultiply_rgba(&self.data)
    }
}

pub fn unpremultiply_rgba(data: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    for px in out.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a < 255 {
            let un = |c: u8| -> u8 { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
            px[0] = un(px[0]);
            px[1] = un(px[1]);
            px[2] = un(px[2]);
        }
    }
    out
}

fn round_size(value: f64) -> u32 {
    // QSizeF::toSize -> qRound (half away from zero), clamped to >= 1 for canvases.
    let rounded = value.round();
    if rounded < 1.0 { 1 } else { rounded as u32 }
}

#[inline]
fn premul_pixel(rgba: &[u8], index: usize) -> [f64; 4] {
    let base = index * 4;
    let a = rgba[base + 3] as f64 / 255.0;
    [
        rgba[base] as f64 * a,
        rgba[base + 1] as f64 * a,
        rgba[base + 2] as f64 * a,
        a,
    ]
}

/// Draw `src` (straight RGBA, src_w x src_h) into the premultiplied RGBA `dst`
/// at (dst_x, dst_y) with size (target_w, target_h). Smooth = bilinear, else
/// nearest-neighbour. Out-of-bounds pixels are clipped.
#[allow(clippy::too_many_arguments)]
pub fn draw_rgba_scaled(
    dst: &mut [u8],
    dst_width: u32,
    dst_height: u32,
    src: &[u8],
    src_width: u32,
    src_height: u32,
    dst_x: i64,
    dst_y: i64,
    target_w: u32,
    target_h: u32,
    smooth: bool,
) {
    if src_width == 0 || src_height == 0 || target_w == 0 || target_h == 0 {
        return;
    }
    let dw = dst_width as i64;
    let dh = dst_height as i64;
    let sw = src_width as usize;
    let sh = src_height as usize;
    if src.len() < sw * sh * 4 {
        return;
    }
    let sx_scale = src_width as f64 / target_w as f64;
    let sy_scale = src_height as f64 / target_h as f64;
    for ty in 0..target_h as i64 {
        let py = dst_y + ty;
        if py < 0 || py >= dh {
            continue;
        }
        for tx in 0..target_w as i64 {
            let px = dst_x + tx;
            if px < 0 || px >= dw {
                continue;
            }
            let sample = if smooth {
                let fx = ((tx as f64 + 0.5) * sx_scale - 0.5).clamp(0.0, (sw - 1) as f64);
                let fy = ((ty as f64 + 0.5) * sy_scale - 0.5).clamp(0.0, (sh - 1) as f64);
                let x0 = fx.floor() as usize;
                let y0 = fy.floor() as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let y1 = (y0 + 1).min(sh - 1);
                let wx = fx - x0 as f64;
                let wy = fy - y0 as f64;
                let p00 = premul_pixel(src, y0 * sw + x0);
                let p10 = premul_pixel(src, y0 * sw + x1);
                let p01 = premul_pixel(src, y1 * sw + x0);
                let p11 = premul_pixel(src, y1 * sw + x1);
                let mut out = [0.0; 4];
                for c in 0..4 {
                    let top = p00[c] * (1.0 - wx) + p10[c] * wx;
                    let bottom = p01[c] * (1.0 - wx) + p11[c] * wx;
                    out[c] = top * (1.0 - wy) + bottom * wy;
                }
                out
            } else {
                let sx = (((tx as f64 + 0.5) * sx_scale).floor() as usize).min(sw - 1);
                let sy = (((ty as f64 + 0.5) * sy_scale).floor() as usize).min(sh - 1);
                premul_pixel(src, sy * sw + sx)
            };
            let di = (py as usize * dst_width as usize + px as usize) * 4;
            let da = dst[di + 3] as f64 / 255.0;
            let inv = 1.0 - sample[3];
            let out_a = sample[3] + da * inv;
            if out_a <= 0.0 {
                dst[di..di + 4].fill(0);
                continue;
            }
            let dr = dst[di] as f64 / 255.0;
            let dg = dst[di + 1] as f64 / 255.0;
            let db = dst[di + 2] as f64 / 255.0;
            dst[di] = ((sample[0] + dr * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
            dst[di + 1] = ((sample[1] + dg * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
            dst[di + 2] = ((sample[2] + db * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
            dst[di + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Port of ImagePlatformKWin.cpp combinedImage.
///
/// Divergence documented: C++ draws at `logicalXY * dpr` without subtracting the
/// union origin (which would clip monitors left/above the origin); we translate
/// all monitors by `-imageRect.topLeft()` and record `logical_x/y` so
/// `scaledImageFromSubGeometry` sees the right canvas rect even with negative
/// monitor coordinates.
pub fn combine_images(captures: &[ScreenCapture]) -> Result<ComposedImage, CaptureError> {
    if captures.is_empty() {
        return Err(CaptureError::InvalidMetadata(
            "combinedImage sem imagens".into(),
        ));
    }
    for capture in captures {
        if !(capture.dpr > 0.0 && capture.dpr.is_finite()) {
            return Err(CaptureError::InvalidMetadata(format!(
                "dpr invalido: {}",
                capture.dpr
            )));
        }
        if !(capture.logical_x.is_finite() && capture.logical_y.is_finite()) {
            return Err(CaptureError::InvalidMetadata("logicalXY invalido".into()));
        }
        capture.image.validate()?;
    }

    let rgbs: Vec<Vec<u8>> = captures
        .iter()
        .map(|c| c.image.to_rgba8())
        .collect::<Result<Vec<_>, _>>()?;

    if captures.len() == 1 {
        let c = &captures[0];
        return Ok(ComposedImage {
            data: rgbs.into_iter().next().unwrap(),
            width: c.image.width,
            height: c.image.height,
            dpr: c.dpr,
            logical_x: c.logical_x,
            logical_y: c.logical_y,
            sub_geometries: Vec::new(),
            premultiplied: false,
        });
    }

    let mut union = RectF::default();
    let mut max_dpr = 0.0f64;
    let mut sub_geometries = Vec::with_capacity(captures.len());
    for (capture, _) in captures.iter().zip(rgbs.iter()) {
        let dpr = capture.dpr;
        let logical_w = capture.image.width as f64 / dpr;
        let logical_h = capture.image.height as f64 / dpr;
        let rect = RectF::new(capture.logical_x, capture.logical_y, logical_w, logical_h);
        max_dpr = max_dpr.max(dpr);
        union = if sub_geometries.is_empty() {
            rect
        } else {
            union.united(&rect)
        };
        sub_geometries.push(SubGeometry {
            x: capture.logical_x,
            y: capture.logical_y,
            width: logical_w,
            height: logical_h,
            dpr,
        });
    }

    let all_same_dpr = captures.iter().all(|c| c.dpr == max_dpr);
    let final_dpr = if all_same_dpr {
        max_dpr
    } else {
        max_dpr.ceil()
    };
    let final_w = round_size(union.width * final_dpr);
    let final_h = round_size(union.height * final_dpr);
    let mut dst = vec![0u8; final_w as usize * final_h as usize * 4];

    for ((capture, rgba), _) in captures.iter().zip(rgbs.iter()).zip(sub_geometries.iter()) {
        let rel_x = capture.logical_x - union.x;
        let rel_y = capture.logical_y - union.y;
        if all_same_dpr {
            // Same path as C++: raw image pixels placed at logicalXY * maxDpr.
            let dx = (rel_x * max_dpr).round() as i64;
            let dy = (rel_y * max_dpr).round() as i64;
            draw_rgba_scaled(
                &mut dst,
                final_w,
                final_h,
                rgba,
                capture.image.width,
                capture.image.height,
                dx,
                dy,
                capture.image.width,
                capture.image.height,
                false,
            );
        } else {
            let pos_x = rel_x * final_dpr;
            let pos_y = rel_y * final_dpr;
            let target_w = round_size((capture.image.width as f64 / capture.dpr) * final_dpr);
            let target_h = round_size((capture.image.height as f64 / capture.dpr) * final_dpr);
            let has_int_dpr = capture.dpr.fract() == 0.0;
            let smooth = !has_int_dpr;
            draw_rgba_scaled(
                &mut dst,
                final_w,
                final_h,
                rgba,
                capture.image.width,
                capture.image.height,
                pos_x.round() as i64,
                pos_y.round() as i64,
                target_w,
                target_h,
                smooth,
            );
        }
    }

    Ok(ComposedImage {
        data: dst,
        width: final_w,
        height: final_h,
        dpr: final_dpr,
        logical_x: union.x,
        logical_y: union.y,
        sub_geometries,
        premultiplied: true,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScalePlan {
    /// maxIntersectingDpr / imageDpr (C++ QTransform::fromScale).
    pub scale: f64,
    /// C++ uses SmoothTransformation when !fastScale.
    pub smooth: bool,
}

/// Port of ExportManager.cpp scaledImageFromSubGeometry decision logic
/// (returns None = keep image unscaled). The actual pixel scaling is done by
/// the export encoder layer.
pub fn scale_decision(
    image_dpr: f64,
    canvas_logical_rect: RectF,
    sub_geometries: &[SubGeometry],
) -> Option<ScalePlan> {
    if sub_geometries.is_empty() || image_dpr <= 0.0 || !image_dpr.is_finite() {
        return None;
    }
    let has_int_image_dpr = image_dpr.fract() == 0.0;
    let mut max_intersecting_dpr = 1.0f64;
    let mut all_int_intersecting_dprs = has_int_image_dpr;
    let mut dprs: Vec<f64> = Vec::new();
    for sub in sub_geometries {
        let rect = sub.to_rect();
        if !rect.intersects(&canvas_logical_rect) {
            continue;
        }
        all_int_intersecting_dprs = all_int_intersecting_dprs && sub.dpr.fract() == 0.0;
        max_intersecting_dpr = max_intersecting_dpr.max(sub.dpr);
        if !dprs.contains(&sub.dpr) {
            dprs.push(sub.dpr);
        }
    }
    let invalid_dpr = max_intersecting_dpr <= 0.0;
    let fast_scale = !invalid_dpr && (image_dpr % max_intersecting_dpr) == 0.0;
    if invalid_dpr
        || max_intersecting_dpr == image_dpr
        || (dprs.len() > 1 && !fast_scale && !all_int_intersecting_dprs)
    {
        return None;
    }
    Some(ScalePlan {
        scale: max_intersecting_dpr / image_dpr,
        smooth: !fast_scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PixelFormat;

    #[test]
    fn single_capture_returns_unchanged_without_subgeometries() {
        let cap = screen_capture(2, 2, [255, 0, 0, 255], 0.0, 0.0, 1.0);
        let out = combine_images(&[cap]).unwrap();
        assert_eq!((out.width, out.height, out.dpr), (2, 2, 1.0));
        assert_eq!((out.logical_x, out.logical_y), (0.0, 0.0));
        assert!(out.sub_geometries.is_empty());
        assert!(!out.premultiplied);
        assert!(
            out.data
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p == &[255, 0, 0, 255])
        );
        assert!(combine_images(&[]).is_err());
    }

    #[test]
    fn same_dpr_side_by_side_composition() {
        let a = screen_capture(2, 2, [255, 0, 0, 255], 0.0, 0.0, 1.0);
        let b = screen_capture(2, 2, [0, 0, 255, 255], 2.0, 0.0, 1.0);
        let out = combine_images(&[a, b]).unwrap();
        assert_eq!((out.width, out.height, out.dpr), (4, 2, 1.0));
        assert!(out.premultiplied);
        assert_eq!(out.sub_geometries.len(), 2);
        assert_eq!(
            out.sub_geometries[0],
            SubGeometry {
                x: 0.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
                dpr: 1.0
            }
        );
        assert_eq!(
            out.sub_geometries[1],
            SubGeometry {
                x: 2.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
                dpr: 1.0
            }
        );
        let px = |x: u32, y: u32| -> [u8; 4] {
            let i = (y * out.width + x) as usize * 4;
            [
                out.data[i],
                out.data[i + 1],
                out.data[i + 2],
                out.data[i + 3],
            ]
        };
        assert_eq!(px(0, 0), [255, 0, 0, 255]);
        assert_eq!(px(1, 1), [255, 0, 0, 255]);
        assert_eq!(px(2, 0), [0, 0, 255, 255]);
        assert_eq!(px(3, 1), [0, 0, 255, 255]);
    }

    #[test]
    fn negative_logical_coordinates_are_translated_to_canvas() {
        let a = screen_capture(1, 1, [255, 0, 0, 255], -1.0, 0.0, 1.0);
        let b = screen_capture(1, 1, [0, 255, 0, 255], 1.0, 0.0, 1.0);
        let out = combine_images(&[a, b]).unwrap();
        assert_eq!((out.width, out.height), (3, 1));
        assert_eq!((out.logical_x, out.logical_y), (-1.0, 0.0));
        let px = |x: usize| -> [u8; 4] {
            let i = x * 4;
            [
                out.data[i],
                out.data[i + 1],
                out.data[i + 2],
                out.data[i + 3],
            ]
        };
        assert_eq!(px(0), [255, 0, 0, 255]);
        assert_eq!(px(1), [0, 0, 0, 0]); // empty gap stays transparent
        assert_eq!(px(2), [0, 255, 0, 255]);
    }

    #[test]
    fn same_fractional_dpr_composition_uses_pixel_sizes() {
        // 2x2 pixels at dpr 2 => 1x1 logical each, side by side.
        let a = screen_capture(2, 2, [255, 0, 0, 255], 0.0, 0.0, 2.0);
        let b = screen_capture(2, 2, [0, 0, 255, 255], 1.0, 0.0, 2.0);
        let out = combine_images(&[a, b]).unwrap();
        assert_eq!((out.width, out.height, out.dpr), (4, 2, 2.0));
        assert_eq!(out.sub_geometries[0].width, 1.0);
        let px = |x: u32| -> [u8; 4] {
            let i = x as usize * 4;
            [
                out.data[i],
                out.data[i + 1],
                out.data[i + 2],
                out.data[i + 3],
            ]
        };
        assert_eq!(px(0), [255, 0, 0, 255]);
        assert_eq!(px(1), [255, 0, 0, 255]);
        assert_eq!(px(2), [0, 0, 255, 255]);
        assert_eq!(px(3), [0, 0, 255, 255]);
    }

    #[test]
    fn mixed_fractional_dpr_upscales_to_ceil_max_dpr() {
        // A: 2x2 px @1.0 => 2x2 logical at (0,0). B: 3x3 px @1.5 => 2x2 logical at (2,0).
        let a = screen_capture(2, 2, [255, 0, 0, 255], 0.0, 0.0, 1.0);
        let b = screen_capture(3, 3, [0, 255, 0, 255], 2.0, 0.0, 1.5);
        let out = combine_images(&[a, b]).unwrap();
        // union logical 4x2; maxDpr 1.5 not all same => finalDpr ceil(1.5)=2 => 8x4.
        assert_eq!((out.width, out.height, out.dpr), (8, 4, 2.0));
        assert_eq!(out.sub_geometries.len(), 2);
        assert_eq!(
            out.sub_geometries[1],
            SubGeometry {
                x: 2.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
                dpr: 1.5
            }
        );
        let px = |x: u32, y: u32| -> [u8; 4] {
            let i = (y * out.width + x) as usize * 4;
            [
                out.data[i],
                out.data[i + 1],
                out.data[i + 2],
                out.data[i + 3],
            ]
        };
        // A covers x=0..4, B covers x=4..8 (both target 4x4 in final pixels).
        assert_eq!(px(0, 0), [255, 0, 0, 255]);
        assert_eq!(px(3, 3), [255, 0, 0, 255]);
        assert_eq!(px(4, 0), [0, 255, 0, 255]);
        assert_eq!(px(7, 3), [0, 255, 0, 255]);
    }

    #[test]
    fn mixed_integer_dpr_uses_ceil_max_and_fast_scale() {
        // A 1x1 px @1.0 (logical 1x1) at 0; B 2x2 px @2.0 (logical 1x1) at 1.
        let a = screen_capture(1, 1, [255, 0, 0, 255], 0.0, 0.0, 1.0);
        let b = screen_capture(2, 2, [0, 0, 255, 255], 1.0, 0.0, 2.0);
        let out = combine_images(&[a, b]).unwrap();
        // union 2x1 logical, maxDpr 2, allSame=false, finalDpr=2 => 4x2.
        assert_eq!((out.width, out.height, out.dpr), (4, 2, 2.0));
        let px = |x: u32| -> [u8; 4] {
            let i = x as usize * 4;
            [
                out.data[i],
                out.data[i + 1],
                out.data[i + 2],
                out.data[i + 3],
            ]
        };
        assert_eq!(px(0), [255, 0, 0, 255]);
        assert_eq!(px(1), [255, 0, 0, 255]);
        assert_eq!(px(2), [0, 0, 255, 255]);
        assert_eq!(px(3), [0, 0, 255, 255]);
    }

    #[test]
    fn composed_premultiplied_can_be_unpremultiplied() {
        // Single capture stays straight; fake a premultiplied composed image.
        let composed = ComposedImage {
            data: vec![64, 0, 0, 128],
            width: 1,
            height: 1,
            dpr: 1.0,
            logical_x: 0.0,
            logical_y: 0.0,
            sub_geometries: vec![],
            premultiplied: true,
        };
        assert_eq!(composed.to_straight_rgba8(), vec![128, 0, 0, 128]);
        let straight = ComposedImage {
            premultiplied: false,
            data: vec![10, 20, 30, 40],
            ..composed
        };
        assert_eq!(straight.to_straight_rgba8(), vec![10, 20, 30, 40]);
    }

    #[test]
    fn scale_decision_matches_scaled_image_from_sub_geometry() {
        let canvas = RectF::new(0.0, 0.0, 10.0, 10.0);
        let sub = |x, y, w, h, dpr| SubGeometry {
            x,
            y,
            width: w,
            height: h,
            dpr,
        };
        // No subgeometries -> unscaled.
        assert_eq!(scale_decision(1.0, canvas, &[]), None);
        // max intersecting dpr == image dpr -> unscaled.
        assert_eq!(
            scale_decision(2.0, canvas, &[sub(0.0, 0.0, 10.0, 10.0, 2.0)]),
            None
        );
        // imageDpr 2, intersecting sub dpr 1 -> scale 0.5, fast/nearest.
        assert_eq!(
            scale_decision(2.0, canvas, &[sub(0.0, 0.0, 5.0, 5.0, 1.0)]),
            Some(ScalePlan {
                scale: 0.5,
                smooth: false
            })
        );
        // imageDpr 2, sub dpr 1.5 -> scale 0.75, smooth (not fast).
        assert_eq!(
            scale_decision(2.0, canvas, &[sub(0.0, 0.0, 5.0, 5.0, 1.5)]),
            Some(ScalePlan {
                scale: 0.75,
                smooth: true
            })
        );
        // imageDpr 1, sub dpr 2 -> scale 2.0; 1 % 2 != 0 => not fast, smooth (upscale).
        assert_eq!(
            scale_decision(1.0, canvas, &[sub(0.0, 0.0, 10.0, 10.0, 2.0)]),
            Some(ScalePlan {
                scale: 2.0,
                smooth: true
            })
        );
        // Non-intersecting subgeometries are ignored.
        let far = sub(50.0, 50.0, 5.0, 5.0, 3.0);
        let near = sub(0.0, 0.0, 5.0, 5.0, 1.0);
        assert_eq!(
            scale_decision(2.0, canvas, &[near, far]),
            Some(ScalePlan {
                scale: 0.5,
                smooth: false
            })
        );
        // Multiple intersecting non-integer dprs with non-fast scale => unscaled
        // (imageDpr 1.5, subs 1.0 and 2.5 -> max 2.5, 1.5 % 2.5 != 0, not all ints, >1 dpr).
        assert_eq!(
            scale_decision(
                1.5,
                canvas,
                &[sub(0.0, 0.0, 5.0, 5.0, 1.0), sub(2.0, 0.0, 5.0, 5.0, 2.5)]
            ),
            None
        );
        // Invalid image dpr.
        assert_eq!(
            scale_decision(0.0, canvas, &[sub(0.0, 0.0, 5.0, 5.0, 1.0)]),
            None
        );
    }

    fn screen_capture(
        width: u32,
        height: u32,
        color: [u8; 4],
        logical_x: f64,
        logical_y: f64,
        dpr: f64,
    ) -> ScreenCapture {
        let data = color.repeat((width * height) as usize);
        let image = CapturedImage {
            data,
            width,
            height,
            stride: width * 4,
            format: PixelFormat::Rgba8888,
            scale: dpr,
            capture_type: Some("raw".into()),
            screen: None,
            caption: None,
            logical_x,
            logical_y,
            sub_geometries: Vec::new(),
        };
        ScreenCapture {
            image,
            logical_x,
            logical_y,
            dpr,
        }
    }
}
