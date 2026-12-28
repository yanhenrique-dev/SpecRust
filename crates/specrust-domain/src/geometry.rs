//! Port of `src/Geometry.cpp` / `src/Geometry.h` (Spectacle 6.8.80).
//!
//! Pure geometry with Qt-compatible `QRectF` semantics (unnormalized rectangles
//! are allowed; edge setters keep the opposite edge). Platform is explicit
//! instead of reading KWindowSystem globals.

#![allow(clippy::too_many_arguments)]

/// Screen coordinate platform relevant to Geometry's conversions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    X11,
    Wayland,
}

/// Bitmask equivalent of `Qt::Orientations` (`Qt::Horizontal | Qt::Vertical`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axes(u8);

impl Axes {
    pub const HORIZONTAL: Self = Self(0b01);
    pub const VERTICAL: Self = Self(0b10);
    pub const BOTH: Self = Self(0b11);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl std::ops::BitOr for Axes {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Qt-compatible `QPointF` (x, y).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub const fn scaled(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
    pub const fn divided(self, divisor: f64) -> Self {
        Self::new(self.x / divisor, self.y / divisor)
    }
}

/// Qt-compatible `QSizeF` (width, height).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
    pub const fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
    pub const fn is_null(self) -> bool {
        q_is_null(self.width) && q_is_null(self.height)
    }
    pub const fn scaled(self, factor: f64) -> Self {
        Self::new(self.width * factor, self.height * factor)
    }
    /// QSizeF::toSize() -> QSize (qRound on each axis).
    pub fn to_size(self) -> (i32, i32) {
        (self.width.round() as i32, self.height.round() as i32)
    }
}

const fn q_is_null(value: f64) -> bool {
    value <= 1e-12 && value >= -1e-12
}

/// Qt-compatible `QRectF`: x, y, width, height; width/height may be negative.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub const fn left(self) -> f64 {
        self.x
    }
    pub const fn right(self) -> f64 {
        self.x + self.width
    }
    pub const fn top(self) -> f64 {
        self.y
    }
    pub const fn bottom(self) -> f64 {
        self.y + self.height
    }
    pub const fn top_left(self) -> PointF {
        PointF::new(self.x, self.y)
    }
    pub const fn size(self) -> SizeF {
        SizeF::new(self.width, self.height)
    }
    pub fn normalized(self) -> Self {
        let mut result = self;
        if result.width < 0.0 {
            result.x += result.width;
            result.width = -result.width;
        }
        if result.height < 0.0 {
            result.y += result.height;
            result.height = -result.height;
        }
        result
    }
    pub fn set_left(&mut self, pos: f64) {
        let right = self.right();
        self.x = pos;
        self.width = right - pos;
    }
    pub fn set_right(&mut self, pos: f64) {
        self.width = pos - self.x;
    }
    pub fn set_top(&mut self, pos: f64) {
        let bottom = self.bottom();
        self.y = pos;
        self.height = bottom - pos;
    }
    pub fn set_bottom(&mut self, pos: f64) {
        self.height = pos - self.y;
    }
    pub fn move_left(&mut self, pos: f64) {
        self.x = pos;
    }
    pub fn move_right(&mut self, pos: f64) {
        self.x = pos - self.width;
    }
    pub fn move_top(&mut self, pos: f64) {
        self.y = pos;
    }
    pub fn move_bottom(&mut self, pos: f64) {
        self.y = pos - self.height;
    }
    /// QRectF::isEmpty(): width <= 0 or height <= 0.
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
    pub fn is_null(&self) -> bool {
        q_is_null(self.width) && q_is_null(self.height)
    }
    pub fn adjusted(self, xp1: f64, yp1: f64, xp2: f64, yp2: f64) -> Self {
        Self::new(
            self.x + xp1,
            self.y + yp1,
            self.width - xp1 + xp2,
            self.height - yp1 + yp2,
        )
    }
    pub fn contains_point(&self, point: PointF) -> bool {
        let (left, right) = if self.width < 0.0 {
            (self.x + self.width, self.x)
        } else {
            (self.x, self.x + self.width)
        };
        if left == right {
            return false;
        }
        let (top, bottom) = if self.height < 0.0 {
            (self.y + self.height, self.y)
        } else {
            (self.y, self.y + self.height)
        };
        if top == bottom {
            return false;
        }
        point.x >= left && point.x <= right && point.y >= top && point.y <= bottom
    }
    pub fn contains_rect(&self, other: &Self) -> bool {
        let a = self.normalized();
        if a.width == 0.0 || a.height == 0.0 {
            return false;
        }
        let b = other.normalized();
        if b.width == 0.0 || b.height == 0.0 {
            return false;
        }
        b.left() >= a.left()
            && b.right() <= a.right()
            && b.top() >= a.top()
            && b.bottom() <= a.bottom()
    }
    pub fn intersects(&self, other: &Self) -> bool {
        let a = self.normalized();
        let b = other.normalized();
        if a.width <= 0.0 || a.height <= 0.0 || b.width <= 0.0 || b.height <= 0.0 {
            return false;
        }
        a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom()
    }
    pub fn intersected(&self, other: &Self) -> Self {
        let a = self.normalized();
        let b = other.normalized();
        let left = a.left().max(b.left());
        let top = a.top().max(b.top());
        let right = a.right().min(b.right());
        let bottom = a.bottom().min(b.bottom());
        if right < left || bottom < top {
            return Self::default();
        }
        Self::new(left, top, right - left, bottom - top)
    }
    /// QRectF::united() / operator|: bounding rect of both (normalized axes).
    pub fn united(&self, other: &Self) -> Self {
        let a = self.normalized();
        let b = other.normalized();
        let left = a.left().min(b.left());
        let top = a.top().min(b.top());
        let right = a.right().max(b.right());
        let bottom = a.bottom().max(b.bottom());
        Self::new(left, top, right - left, bottom - top)
    }
}

pub fn dpx(dpr: f64) -> f64 {
    1.0 / dpr
}

pub fn dpr_round(value: f64, dpr: f64) -> f64 {
    (value * dpr).round() / dpr
}

pub fn dpr_round_point(point: PointF, dpr: f64) -> PointF {
    PointF::new(dpr_round(point.x, dpr), dpr_round(point.y, dpr))
}

pub fn dpr_ceil(value: f64, dpr: f64) -> f64 {
    (value * dpr).ceil() / dpr
}

pub fn dpr_floor(value: f64, dpr: f64) -> f64 {
    (value * dpr).floor() / dpr
}

pub fn map_from_platform_value(value: f64, dpr: f64, platform: Platform) -> f64 {
    match platform {
        Platform::X11 => value / dpr,
        Platform::Wayland => value,
    }
}

pub fn map_from_platform_point(point: PointF, dpr: f64, platform: Platform) -> PointF {
    PointF::new(
        map_from_platform_value(point.x, dpr, platform),
        map_from_platform_value(point.y, dpr, platform),
    )
}

pub fn map_from_platform_rect(rect: RectF, dpr: f64, platform: Platform) -> RectF {
    if rect.is_empty() || platform == Platform::Wayland {
        return rect;
    }
    RectF::new(rect.x / dpr, rect.y / dpr, rect.width, rect.height)
}

pub fn map_to_platform_value(value: f64, dpr: f64, platform: Platform) -> f64 {
    match platform {
        Platform::X11 => value * dpr,
        Platform::Wayland => value,
    }
}

pub fn map_to_platform_point(point: PointF, dpr: f64, platform: Platform) -> PointF {
    PointF::new(
        map_to_platform_value(point.x, dpr, platform),
        map_to_platform_value(point.y, dpr, platform),
    )
}

pub fn map_to_platform_rect(rect: RectF, dpr: f64, platform: Platform) -> RectF {
    if rect.is_empty() || platform == Platform::Wayland {
        return rect;
    }
    RectF::new(rect.x * dpr, rect.y * dpr, rect.width, rect.height)
}

/// Union of logical screen rects. `screens` is `(geometry, device_pixel_ratio)`.
pub fn logical_screens_rect(screens: &[(RectF, f64)], platform: Platform) -> RectF {
    let mut rect = RectF::default();
    for (screen_rect, dpr) in screens {
        rect = rect.united(&map_from_platform_rect(*screen_rect, *dpr, platform));
    }
    rect
}

pub fn platform_unified_rect(screens: &[RectF]) -> RectF {
    let mut rect = RectF::default();
    for screen_rect in screens {
        rect = rect.united(screen_rect);
    }
    rect
}

pub fn raw_size(size: SizeF, dpr: f64) -> (i32, i32) {
    size.scaled(dpr).to_size()
}

pub fn rect_normalized(rect: RectF) -> RectF {
    rect.normalized()
}

pub fn rect_normalized_xywh(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF::new(x, y, w, h).normalized()
}

pub fn rect_adjusted(rect: RectF, xp1: f64, yp1: f64, xp2: f64, yp2: f64) -> RectF {
    rect.adjusted(xp1, yp1, xp2, yp2)
}

pub fn rect_adjusted_visually(
    rect: RectF,
    mut xp1: f64,
    mut yp1: f64,
    mut xp2: f64,
    mut yp2: f64,
) -> RectF {
    if rect.width < 0.0 {
        std::mem::swap(&mut xp1, &mut xp2);
    }
    if rect.height < 0.0 {
        std::mem::swap(&mut yp1, &mut yp2);
    }
    rect.adjusted(xp1, yp1, xp2, yp2)
}

pub fn rect_scaled(rect: RectF, scale: f64) -> RectF {
    if scale == 1.0 {
        return rect;
    }
    RectF::new(
        rect.x * scale,
        rect.y * scale,
        rect.width * scale,
        rect.height * scale,
    )
}

pub fn rect_intersected(rect1: RectF, rect2: RectF) -> RectF {
    rect1.intersected(&rect2)
}

fn clamp_value(value: f64, min: f64, max: f64) -> f64 {
    // Same as C++ clamp(value, min, max) = max(min, min(value, max)).
    min.max(value.min(max))
}

pub fn rect_bounded(rect: RectF, bounds_rect: RectF, orientations: Axes) -> RectF {
    if rect == bounds_rect {
        return rect;
    }
    let mut new_rect = rect;
    let n_bounds = bounds_rect.normalized();
    if orientations.contains(Axes::HORIZONTAL) {
        if rect.width >= 0.0 {
            new_rect.move_left(clamp_value(
                rect.x,
                n_bounds.x,
                n_bounds.right() - rect.width,
            ));
        } else {
            new_rect.move_right(clamp_value(
                rect.right(),
                n_bounds.x,
                n_bounds.right() - rect.width.abs(),
            ));
        }
    }
    if orientations.contains(Axes::VERTICAL) {
        if rect.height >= 0.0 {
            new_rect.move_top(clamp_value(
                rect.y,
                n_bounds.y,
                n_bounds.bottom() - rect.height.abs(),
            ));
        } else {
            new_rect.move_bottom(clamp_value(
                rect.bottom(),
                n_bounds.y,
                n_bounds.bottom() - rect.height.abs(),
            ));
        }
    }
    new_rect
}

pub fn rect_bounded_xywh(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    bounds_rect: RectF,
    orientations: Axes,
) -> RectF {
    if bounds_rect.is_empty() {
        return RectF::default();
    }
    rect_bounded(RectF::new(x, y, width, height), bounds_rect, orientations)
}

pub fn rect_clipped(rect: RectF, clip_rect: RectF, orientations: Axes) -> RectF {
    if rect == clip_rect {
        return rect;
    }
    let mut new_rect = rect;
    let n_clip = clip_rect.normalized();
    if orientations.contains(Axes::HORIZONTAL) {
        if rect.width >= 0.0 {
            new_rect.set_left(rect.x.max(n_clip.x));
            new_rect.set_right(rect.right().min(n_clip.right()));
        } else {
            new_rect.set_left(rect.x.min(n_clip.right()));
            new_rect.set_right(rect.right().max(n_clip.x));
        }
    }
    if orientations.contains(Axes::VERTICAL) {
        if rect.height >= 0.0 {
            new_rect.set_top(rect.y.max(n_clip.y));
            new_rect.set_bottom(rect.bottom().min(n_clip.bottom()));
        } else {
            new_rect.set_top(rect.y.min(n_clip.bottom()));
            new_rect.set_bottom(rect.bottom().max(n_clip.y));
        }
    }
    new_rect
}

pub fn rect_contains_value(rect: RectF, value: f64, orientations: Axes) -> bool {
    let mut contains = true;
    if orientations.contains(Axes::HORIZONTAL) {
        contains &=
            rect.left().min(rect.right()) <= value && value <= rect.left().max(rect.right());
    }
    if contains && orientations.contains(Axes::VERTICAL) {
        contains &=
            rect.top().min(rect.bottom()) <= value && value <= rect.top().max(rect.bottom());
    }
    contains
}

pub fn rect_contains_point(rect: RectF, point: PointF) -> bool {
    rect.contains_point(point)
}

pub fn rect_contains_xy(rect: RectF, x: f64, y: f64) -> bool {
    rect.contains_point(PointF::new(x, y))
}

pub fn rect_contains_rect(rect1: RectF, rect2: RectF) -> bool {
    rect1.contains_rect(&rect2)
}

pub fn rect_contains_xywh(rect: RectF, x: f64, y: f64, w: f64, h: f64) -> bool {
    rect.contains_rect(&RectF::new(x, y, w, h))
}

pub fn ellipse_contains(
    ellipse_x: f64,
    ellipse_y: f64,
    ellipse_width: f64,
    ellipse_height: f64,
    x: f64,
    y: f64,
) -> bool {
    if ellipse_width <= 0.0 || ellipse_height <= 0.0 {
        return false;
    }
    let x_radius = ellipse_width / 2.0;
    let y_radius = ellipse_height / 2.0;
    let center_x = ellipse_x + x_radius;
    let center_y = ellipse_y + y_radius;
    let dx = (x - center_x) / x_radius;
    let dy = (y - center_y) / y_radius;
    dx * dx + dy * dy <= 1.0
}

pub fn ellipse_contains_rect(rect: RectF, x: f64, y: f64) -> bool {
    ellipse_contains(rect.x, rect.y, rect.width, rect.height, x, y)
}

pub fn ellipse_contains_point(rect: RectF, point: PointF) -> bool {
    ellipse_contains_rect(rect, point.x, point.y)
}

pub fn rect_intersects(rect1: RectF, rect2: RectF) -> bool {
    rect1.intersects(&rect2)
}

pub fn rect_intersects_xywh(rect: RectF, x: f64, y: f64, w: f64, h: f64) -> bool {
    rect.intersects(&RectF::new(x, y, w, h))
}

pub fn is_empty_wh(w: f64, h: f64) -> bool {
    w <= 0.0 || h <= 0.0
}

pub fn is_empty_size(size: SizeF) -> bool {
    size.is_empty()
}

pub fn is_empty_rect(rect: RectF) -> bool {
    rect.is_empty()
}

pub fn is_null_wh(w: f64, h: f64) -> bool {
    q_is_null(w) && q_is_null(h)
}

pub fn is_null_size(size: SizeF) -> bool {
    size.is_null()
}

pub fn is_null_rect(rect: RectF) -> bool {
    rect.is_null()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    fn approx(a: f64, b: f64) {
        assert!((a - b).abs() < EPS, "{a} != {b}");
    }

    fn approx_rect(a: RectF, b: RectF) {
        approx(a.x, b.x);
        approx(a.y, b.y);
        approx(a.width, b.width);
        approx(a.height, b.height);
    }

    #[test]
    fn dpx_and_dpr_helpers() {
        approx(dpx(2.0), 0.5);
        approx(dpr_round(1.26, 2.0), 1.5); // round(2.52)=3 /2
        approx(dpr_round(1.24, 2.0), 1.0); // round(2.48)=2 /2
        approx(dpr_round(2.5, 1.0), 3.0); // std::round away from zero
        approx(dpr_ceil(1.1, 2.0), 1.5);
        approx(dpr_floor(1.9, 2.0), 1.5);
        let p = dpr_round_point(PointF::new(1.26, 1.24), 2.0);
        approx(p.x, 1.5);
        approx(p.y, 1.0);
        assert_eq!(raw_size(SizeF::new(100.4, 50.6), 1.5), (151, 76));
    }

    #[test]
    fn rectf_edge_semantics_match_qt() {
        let mut r = RectF::new(10.0, 20.0, 100.0, 50.0);
        r.move_right(200.0);
        approx_rect(r, RectF::new(100.0, 20.0, 100.0, 50.0));
        r.set_left(30.0);
        approx_rect(r, RectF::new(30.0, 20.0, 170.0, 50.0));
        r.set_right(120.0);
        approx_rect(r, RectF::new(30.0, 20.0, 90.0, 50.0));
        r.set_top(0.0);
        approx_rect(r, RectF::new(30.0, 0.0, 90.0, 70.0));
        r.move_bottom(50.0);
        approx_rect(r, RectF::new(30.0, -20.0, 90.0, 70.0));

        // Negative sizes normalize.
        let neg = RectF::new(100.0, 100.0, -20.0, -30.0);
        approx_rect(neg.normalized(), RectF::new(80.0, 70.0, 20.0, 30.0));
        assert!(neg.is_empty());
        // QRectF::contains normalizes negative widths/heights for the point test.
        assert!(neg.contains_point(PointF::new(90.0, 80.0)));
        assert!(neg.normalized().contains_point(PointF::new(90.0, 80.0)));
        assert!(!neg.contains_point(PointF::new(101.0, 80.0)));
    }

    #[test]
    fn platform_mapping_matches_geometry_cpp() {
        // X11: positions/scalars are divided/multiplied by DPR; size stays logical.
        approx(map_from_platform_value(200.0, 2.0, Platform::X11), 100.0);
        approx(
            map_from_platform_value(200.0, 2.0, Platform::Wayland),
            200.0,
        );
        let r = RectF::new(200.0, 100.0, 800.0, 600.0);
        approx_rect(
            map_from_platform_rect(r, 2.0, Platform::X11),
            RectF::new(100.0, 50.0, 800.0, 600.0),
        );
        approx_rect(map_from_platform_rect(r, 2.0, Platform::Wayland), r);
        approx_rect(
            map_to_platform_rect(RectF::new(100.0, 50.0, 800.0, 600.0), 2.0, Platform::X11),
            r,
        );
        // Empty rect is returned as-is on X11 too.
        let empty = RectF::new(10.0, 10.0, 0.0, 50.0);
        assert_eq!(map_from_platform_rect(empty, 2.0, Platform::X11), empty);
        let p = map_to_platform_point(PointF::new(10.0, 20.0), 1.5, Platform::X11);
        approx(p.x, 15.0);
        approx(p.y, 30.0);
    }

    #[test]
    fn screen_union_helpers() {
        let screens = vec![
            (RectF::new(0.0, 0.0, 1920.0, 1080.0), 1.0),
            (RectF::new(1920.0, 0.0, 2560.0, 1440.0), 1.25),
        ];
        // Wayland keeps logical positions/sizes; union is min/max.
        approx_rect(
            logical_screens_rect(&screens, Platform::Wayland),
            RectF::new(0.0, 0.0, 4480.0, 1440.0),
        );
        // X11 scales top-left by DPR, sizes are already logical.
        let x11 = logical_screens_rect(&screens, Platform::X11);
        // X11 maps only the top-left by DPR; size stays logical:
        // second screen x = 1920/1.25 = 1536, width = 2560 => right = 4096.
        approx_rect(x11, RectF::new(0.0, 0.0, 4096.0, 1440.0));
        approx_rect(
            platform_unified_rect(&[
                RectF::new(0.0, 0.0, 100.0, 100.0),
                RectF::new(100.0, -50.0, 100.0, 100.0),
            ]),
            RectF::new(0.0, -50.0, 200.0, 150.0),
        );
        assert_eq!(
            logical_screens_rect(&[], Platform::Wayland),
            RectF::default()
        );
    }

    #[test]
    fn adjust_and_scale() {
        approx_rect(
            rect_adjusted(RectF::new(10.0, 10.0, 100.0, 50.0), -1.0, -2.0, 3.0, 4.0),
            RectF::new(9.0, 8.0, 104.0, 56.0),
        );
        // Visually adjusted swaps deltas on negative width/height.
        let neg = RectF::new(110.0, 60.0, -100.0, -50.0);
        let adjusted = rect_adjusted_visually(neg, -1.0, -2.0, 3.0, 4.0);
        // width < 0 => swap xp1/xp2 => adjusted(3,-2,-1,4)? height < 0 swaps yp1/yp2 too.
        approx_rect(adjusted, neg.adjusted(3.0, 4.0, -1.0, -2.0));
        let r = RectF::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(rect_scaled(r, 1.0), r);
        approx_rect(rect_scaled(r, 2.0), RectF::new(20.0, 40.0, 60.0, 80.0));
        approx_rect(
            rect_normalized(RectF::new(5.0, 5.0, -2.0, -3.0)),
            RectF::new(3.0, 2.0, 2.0, 3.0),
        );
        approx_rect(
            rect_normalized_xywh(5.0, 5.0, -2.0, -3.0),
            RectF::new(3.0, 2.0, 2.0, 3.0),
        );
    }

    #[test]
    fn intersect_contains_and_intersects() {
        let a = RectF::new(0.0, 0.0, 100.0, 100.0);
        let b = RectF::new(50.0, 50.0, 100.0, 100.0);
        let c = RectF::new(200.0, 0.0, 10.0, 10.0);
        assert!(rect_intersects(a, b));
        assert!(!rect_intersects(a, c));
        assert!(rect_intersects_xywh(a, 99.0, 0.0, 10.0, 10.0));
        approx_rect(rect_intersected(a, b), RectF::new(50.0, 50.0, 50.0, 50.0));
        // Touching edges are not "intersecting" in Qt (empty intersection), but contained points on edge are.
        assert!(!rect_intersects(a, RectF::new(100.0, 0.0, 10.0, 10.0)));
        assert!(rect_contains_point(a, PointF::new(0.0, 0.0)));
        assert!(rect_contains_xy(a, 100.0, 100.0));
        assert!(!rect_contains_xy(a, 101.0, 50.0));
        assert!(rect_contains_rect(a, RectF::new(10.0, 10.0, 20.0, 20.0)));
        assert!(!rect_contains_rect(a, b));
        assert!(rect_contains_xywh(a, 10.0, 10.0, 20.0, 20.0));
        assert!(!rect_contains_rect(a, RectF::new(10.0, 10.0, 0.0, 20.0)));
        assert!(rect_contains_value(
            RectF::new(0.0, 0.0, 100.0, 100.0),
            50.0,
            Axes::BOTH
        ));
        assert!(rect_contains_value(a, 0.0, Axes::HORIZONTAL));
        assert!(!rect_contains_value(a, 101.0, Axes::VERTICAL));
    }

    #[test]
    fn bounded_moves_rect_inside_bounds() {
        let bounds = RectF::new(0.0, 0.0, 1920.0, 1080.0);
        let r = RectF::new(-50.0, 200.0, 300.0, 200.0);
        approx_rect(
            rect_bounded(r, bounds, Axes::BOTH),
            RectF::new(0.0, 200.0, 300.0, 200.0),
        );
        let far = RectF::new(1800.0, 1000.0, 300.0, 200.0);
        approx_rect(
            rect_bounded(far, bounds, Axes::BOTH),
            RectF::new(1620.0, 880.0, 300.0, 200.0),
        );
        // Horizontal-only doesn't touch Y.
        approx_rect(
            rect_bounded(far, bounds, Axes::HORIZONTAL),
            RectF::new(1620.0, 1000.0, 300.0, 200.0),
        );
        // Rect larger than bounds stays at top-left bound.
        let big = RectF::new(-50.0, -50.0, 3000.0, 2000.0);
        approx_rect(
            rect_bounded(big, bounds, Axes::BOTH),
            RectF::new(0.0, 0.0, 3000.0, 2000.0),
        );
        // Empty bounds via xywh returns empty rect.
        assert_eq!(
            rect_bounded_xywh(
                1.0,
                2.0,
                3.0,
                4.0,
                RectF::new(0.0, 0.0, 0.0, 10.0),
                Axes::BOTH
            ),
            RectF::default()
        );
        // Equal rect is returned unchanged.
        assert_eq!(rect_bounded(bounds, bounds, Axes::BOTH), bounds);
    }

    #[test]
    fn clipped_follows_cpp_exact_rect_math() {
        let clip = RectF::new(100.0, 50.0, 500.0, 400.0);
        // Negative rect extending beyond clip -> set_left(min(x, clip.right)), set_right(max(right, clip.x)).
        let neg = RectF::new(500.0, 300.0, -100.0, -100.0); // normalized 400,200..500,300 (inside)
        approx_rect(
            rect_clipped(neg, clip, Axes::BOTH),
            RectF::new(500.0, 300.0, -100.0, -100.0),
        );
        // Wide rect clipped to bounds.
        let wide = RectF::new(0.0, 0.0, 1000.0, 1000.0);
        approx_rect(
            rect_clipped(wide, clip, Axes::BOTH),
            RectF::new(100.0, 50.0, 500.0, 400.0),
        );
        approx_rect(
            rect_clipped(wide, clip, Axes::HORIZONTAL),
            RectF::new(100.0, 0.0, 500.0, 1000.0),
        );
        // No intersection: left/top clamp to clip edge and right/bottom keep original edge
        // values, yielding a Qt-empty rect with negative width/height.
        approx_rect(
            rect_clipped(RectF::new(-50.0, -40.0, 10.0, 10.0), clip, Axes::BOTH),
            RectF::new(100.0, 50.0, -140.0, -80.0),
        );
        assert!(rect_clipped(RectF::new(-50.0, -40.0, 10.0, 10.0), clip, Axes::BOTH).is_empty());
        assert_eq!(rect_clipped(clip, clip, Axes::BOTH), clip);
    }

    #[test]
    fn ellipse_contains_and_empty_null_helpers() {
        let r = RectF::new(0.0, 0.0, 100.0, 50.0);
        // Center and edges.
        assert!(ellipse_contains_rect(r, 50.0, 25.0));
        assert!(ellipse_contains_rect(r, 0.0, 25.0));
        assert!(ellipse_contains_rect(r, 100.0, 25.0));
        assert!(ellipse_contains_point(r, PointF::new(50.0, 50.0)));
        assert!(!ellipse_contains_rect(r, 0.0, 0.0)); // corner outside ellipse
        assert!(!ellipse_contains(0.0, 0.0, 0.0, 50.0, 0.0, 0.0));
        assert!(is_empty_wh(0.0, 10.0));
        assert!(is_empty_size(SizeF::new(-1.0, 5.0)));
        assert!(is_empty_rect(RectF::new(0.0, 0.0, 10.0, -1.0)));
        assert!(is_null_wh(0.0, 0.0));
        assert!(is_null_wh(1e-13, -1e-13));
        assert!(!is_null_wh(0.001, 0.0));
        assert!(is_null_size(SizeF::default()));
        assert!(is_null_rect(RectF::default()));
    }
}
