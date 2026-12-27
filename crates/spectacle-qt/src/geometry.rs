//! QML singleton `Geometry` (port of `src/Geometry.cpp` over
//! `spectacle-domain::geometry`).
//!
//! The platform (X11 vs Wayland) is selected from the Qt QPA/session
//! environment, mirroring `KWindowSystem::isPlatformX11/Wayland`.
#![allow(unsafe_code)]
#![allow(non_snake_case)]

use cxx_qt_lib::{QPointF, QRectF, QSize, QSizeF};
use spectacle_domain::geometry::{self as g, Axes, Platform, PointF, RectF, SizeF};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qpointf.h");
        type QPointF = cxx_qt_lib::QPointF;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qrectf.h");
        type QRectF = cxx_qt_lib::QRectF;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qsize.h");
        type QSize = cxx_qt_lib::QSize;
    }
    unsafe extern "C++" {
        include!("cxx-qt-lib/qsizef.h");
        type QSizeF = cxx_qt_lib::QSizeF;
    }

    unsafe extern "C++" {
        include!("spectacle-qt/cpp/screens_shim.h");
        #[cxx_name = "spectacle_qt_screens_rect"]
        fn screens_rect(logical: bool) -> QRectF;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "spectacle_qt"]
        type Geometry = super::GeometryRust;

        #[qinvokable]
        #[cxx_name = "dpx"]
        fn dpx(&self, dpr: f64) -> f64;

        #[qinvokable]
        #[cxx_name = "dprRound"]
        fn dpr_round_value(&self, value: f64, dpr: f64) -> f64;

        #[qinvokable]
        #[cxx_name = "dprRound"]
        fn dpr_round_point(&self, point: &QPointF, dpr: f64) -> QPointF;

        #[qinvokable]
        #[cxx_name = "dprCeil"]
        fn dpr_ceil(&self, value: f64, dpr: f64) -> f64;

        #[qinvokable]
        #[cxx_name = "dprFloor"]
        fn dpr_floor(&self, value: f64, dpr: f64) -> f64;

        #[qinvokable]
        #[cxx_name = "mapFromPlatformValue"]
        fn map_from_platform_value(&self, value: f64, dpr: f64) -> f64;

        #[qinvokable]
        #[cxx_name = "mapFromPlatformPoint"]
        fn map_from_platform_point(&self, point: &QPointF, dpr: f64) -> QPointF;

        #[qinvokable]
        #[cxx_name = "mapFromPlatformRect"]
        fn map_from_platform_rect(&self, rect: &QRectF, dpr: f64) -> QRectF;

        #[qinvokable]
        #[cxx_name = "mapToPlatformValue"]
        fn map_to_platform_value(&self, value: f64, dpr: f64) -> f64;

        #[qinvokable]
        #[cxx_name = "mapToPlatformPoint"]
        fn map_to_platform_point(&self, point: &QPointF, dpr: f64) -> QPointF;

        #[qinvokable]
        #[cxx_name = "mapToPlatformRect"]
        fn map_to_platform_rect(&self, rect: &QRectF, dpr: f64) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rawSize"]
        fn raw_size(&self, size: &QSizeF, dpr: f64) -> QSize;

        #[qinvokable]
        #[cxx_name = "rectNormalized"]
        fn rect_normalized_rect(&self, rect: &QRectF) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectNormalized"]
        fn rect_normalized_xywh(&self, x: f64, y: f64, w: f64, h: f64) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectAdjusted"]
        fn rect_adjusted(&self, rect: &QRectF, xp1: f64, yp1: f64, xp2: f64, yp2: f64) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectAdjustedVisually"]
        fn rect_adjusted_visually(
            &self,
            rect: &QRectF,
            xp1: f64,
            yp1: f64,
            xp2: f64,
            yp2: f64,
        ) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectScaled"]
        fn rect_scaled(&self, rect: &QRectF, scale: f64) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectIntersected"]
        fn rect_intersected(&self, rect1: &QRectF, rect2: &QRectF) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectBounded"]
        fn rect_bounded_xywh(
            &self,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
            bounds_rect: &QRectF,
        ) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectClipped"]
        fn rect_clipped(&self, rect: &QRectF, clip_rect: &QRectF) -> QRectF;

        #[qinvokable]
        #[cxx_name = "rectContains"]
        fn rect_contains_rect(&self, rect1: &QRectF, rect2: &QRectF) -> bool;

        #[qinvokable]
        #[cxx_name = "rectContains"]
        fn rect_contains_xy(&self, rect: &QRectF, x: f64, y: f64) -> bool;

        #[qinvokable]
        #[cxx_name = "rectContains"]
        fn rect_contains_xywh(&self, rect: &QRectF, x: f64, y: f64, w: f64, h: f64) -> bool;

        #[qinvokable]
        #[cxx_name = "ellipseContains"]
        fn ellipse_contains_xy(&self, rect: &QRectF, x: f64, y: f64) -> bool;

        #[qinvokable]
        #[cxx_name = "ellipseContains"]
        fn ellipse_contains_rect_xy(
            &self,
            ellipse_x: f64,
            ellipse_y: f64,
            ellipse_width: f64,
            ellipse_height: f64,
            x: f64,
            y: f64,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "rectIntersects"]
        fn rect_intersects_rect(&self, rect1: &QRectF, rect2: &QRectF) -> bool;

        #[qinvokable]
        #[cxx_name = "rectIntersects"]
        fn rect_intersects_xywh(&self, rect: &QRectF, x: f64, y: f64, w: f64, h: f64) -> bool;
        #[qinvokable]
        #[cxx_name = "logicalScreensRect"]
        fn logical_screens_rect(&self) -> QRectF;

        #[qinvokable]
        #[cxx_name = "platformUnifiedRect"]
        fn platform_unified_rect(&self) -> QRectF;

        #[qinvokable]
        #[cxx_name = "isEmpty"]
        fn is_empty_wh(&self, w: f64, h: f64) -> bool;

        #[qinvokable]
        #[cxx_name = "isEmpty"]
        fn is_empty_size(&self, size: &QSizeF) -> bool;

        #[qinvokable]
        #[cxx_name = "isEmpty"]
        fn is_empty_rect(&self, rect: &QRectF) -> bool;

        #[qinvokable]
        #[cxx_name = "isNull"]
        fn is_null_wh(&self, w: f64, h: f64) -> bool;

        #[qinvokable]
        #[cxx_name = "isNull"]
        fn is_null_size(&self, size: &QSizeF) -> bool;

        #[qinvokable]
        #[cxx_name = "isNull"]
        fn is_null_rect(&self, rect: &QRectF) -> bool;

        // Extra além do C++ (lá é rectContains(rect, valor, orientations), ambíguo
        // com rectContains(rect, x, y) no QML). orientations: 1=Horizontal, 2=Vertical.
        #[qinvokable]
        #[cxx_name = "rectContainsValue"]
        fn rect_contains_value(&self, rect: &QRectF, value: f64, orientations: i32) -> bool;
    }
}

#[derive(Default)]
pub struct GeometryRust;

fn platform() -> Platform {
    let qpa = std::env::var("QT_QPA_PLATFORM").unwrap_or_default();
    if qpa.contains("xcb") || qpa.contains("x11") {
        return Platform::X11;
    }
    if qpa.contains("offscreen") || qpa.contains("wayland") {
        return Platform::Wayland;
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        Platform::Wayland
    } else if std::env::var_os("DISPLAY").is_some() {
        Platform::X11
    } else {
        Platform::Wayland
    }
}

fn rect_from_q(rect: &QRectF) -> RectF {
    RectF::new(rect.x(), rect.y(), rect.width(), rect.height())
}

fn qrect(rect: RectF) -> QRectF {
    QRectF::new(rect.x, rect.y, rect.width, rect.height)
}

fn point_from_q(point: &QPointF) -> PointF {
    PointF::new(point.x(), point.y())
}

fn qpointf(point: PointF) -> QPointF {
    QPointF::new(point.x, point.y)
}

impl qobject::Geometry {
    pub fn dpx(&self, dpr: f64) -> f64 {
        g::dpx(dpr)
    }

    pub fn dpr_round_value(&self, value: f64, dpr: f64) -> f64 {
        g::dpr_round(value, dpr)
    }

    pub fn dpr_round_point(&self, point: &QPointF, dpr: f64) -> QPointF {
        qpointf(g::dpr_round_point(point_from_q(point), dpr))
    }

    pub fn dpr_ceil(&self, value: f64, dpr: f64) -> f64 {
        g::dpr_ceil(value, dpr)
    }

    pub fn dpr_floor(&self, value: f64, dpr: f64) -> f64 {
        g::dpr_floor(value, dpr)
    }

    pub fn map_from_platform_value(&self, value: f64, dpr: f64) -> f64 {
        g::map_from_platform_value(value, dpr, platform())
    }

    pub fn map_from_platform_point(&self, point: &QPointF, dpr: f64) -> QPointF {
        qpointf(g::map_from_platform_point(
            point_from_q(point),
            dpr,
            platform(),
        ))
    }

    pub fn map_from_platform_rect(&self, rect: &QRectF, dpr: f64) -> QRectF {
        qrect(g::map_from_platform_rect(
            rect_from_q(rect),
            dpr,
            platform(),
        ))
    }

    pub fn map_to_platform_value(&self, value: f64, dpr: f64) -> f64 {
        g::map_to_platform_value(value, dpr, platform())
    }

    pub fn map_to_platform_point(&self, point: &QPointF, dpr: f64) -> QPointF {
        qpointf(g::map_to_platform_point(
            point_from_q(point),
            dpr,
            platform(),
        ))
    }

    pub fn map_to_platform_rect(&self, rect: &QRectF, dpr: f64) -> QRectF {
        qrect(g::map_to_platform_rect(rect_from_q(rect), dpr, platform()))
    }

    pub fn raw_size(&self, size: &QSizeF, dpr: f64) -> QSize {
        let (w, h) = g::raw_size(SizeF::new(size.width(), size.height()), dpr);
        QSize::new(w, h)
    }

    pub fn rect_normalized_rect(&self, rect: &QRectF) -> QRectF {
        qrect(g::rect_normalized(rect_from_q(rect)))
    }

    pub fn rect_normalized_xywh(&self, x: f64, y: f64, w: f64, h: f64) -> QRectF {
        qrect(g::rect_normalized_xywh(x, y, w, h))
    }

    pub fn rect_adjusted(&self, rect: &QRectF, xp1: f64, yp1: f64, xp2: f64, yp2: f64) -> QRectF {
        qrect(g::rect_adjusted(rect_from_q(rect), xp1, yp1, xp2, yp2))
    }

    pub fn rect_adjusted_visually(
        &self,
        rect: &QRectF,
        xp1: f64,
        yp1: f64,
        xp2: f64,
        yp2: f64,
    ) -> QRectF {
        qrect(g::rect_adjusted_visually(
            rect_from_q(rect),
            xp1,
            yp1,
            xp2,
            yp2,
        ))
    }

    pub fn rect_scaled(&self, rect: &QRectF, scale: f64) -> QRectF {
        qrect(g::rect_scaled(rect_from_q(rect), scale))
    }

    pub fn rect_intersected(&self, rect1: &QRectF, rect2: &QRectF) -> QRectF {
        qrect(g::rect_intersected(rect_from_q(rect1), rect_from_q(rect2)))
    }

    pub fn rect_bounded_xywh(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        bounds_rect: &QRectF,
    ) -> QRectF {
        qrect(g::rect_bounded_xywh(
            x,
            y,
            width,
            height,
            rect_from_q(bounds_rect),
            Axes::BOTH,
        ))
    }

    pub fn rect_clipped(&self, rect: &QRectF, clip_rect: &QRectF) -> QRectF {
        qrect(g::rect_clipped(
            rect_from_q(rect),
            rect_from_q(clip_rect),
            Axes::BOTH,
        ))
    }

    pub fn rect_contains_rect(&self, rect1: &QRectF, rect2: &QRectF) -> bool {
        g::rect_contains_rect(rect_from_q(rect1), rect_from_q(rect2))
    }

    pub fn rect_contains_xy(&self, rect: &QRectF, x: f64, y: f64) -> bool {
        g::rect_contains_xy(rect_from_q(rect), x, y)
    }

    pub fn rect_contains_xywh(&self, rect: &QRectF, x: f64, y: f64, w: f64, h: f64) -> bool {
        g::rect_contains_xywh(rect_from_q(rect), x, y, w, h)
    }

    pub fn ellipse_contains_xy(&self, rect: &QRectF, x: f64, y: f64) -> bool {
        g::ellipse_contains_rect(rect_from_q(rect), x, y)
    }

    pub fn ellipse_contains_rect_xy(
        &self,
        ellipse_x: f64,
        ellipse_y: f64,
        ellipse_width: f64,
        ellipse_height: f64,
        x: f64,
        y: f64,
    ) -> bool {
        g::ellipse_contains(ellipse_x, ellipse_y, ellipse_width, ellipse_height, x, y)
    }

    pub fn rect_intersects_rect(&self, rect1: &QRectF, rect2: &QRectF) -> bool {
        g::rect_intersects(rect_from_q(rect1), rect_from_q(rect2))
    }

    pub fn rect_intersects_xywh(&self, rect: &QRectF, x: f64, y: f64, w: f64, h: f64) -> bool {
        g::rect_intersects_xywh(rect_from_q(rect), x, y, w, h)
    }
    pub fn logical_screens_rect(&self) -> QRectF {
        qobject::screens_rect(true)
    }

    pub fn platform_unified_rect(&self) -> QRectF {
        qobject::screens_rect(false)
    }

    pub fn is_empty_wh(&self, w: f64, h: f64) -> bool {
        g::is_empty_wh(w, h)
    }

    pub fn is_empty_size(&self, size: &QSizeF) -> bool {
        g::is_empty_size(SizeF::new(size.width(), size.height()))
    }

    pub fn is_empty_rect(&self, rect: &QRectF) -> bool {
        g::is_empty_rect(rect_from_q(rect))
    }

    pub fn is_null_wh(&self, w: f64, h: f64) -> bool {
        g::is_null_wh(w, h)
    }

    pub fn is_null_size(&self, size: &QSizeF) -> bool {
        g::is_null_size(SizeF::new(size.width(), size.height()))
    }

    pub fn is_null_rect(&self, rect: &QRectF) -> bool {
        g::is_null_rect(rect_from_q(rect))
    }

    pub fn rect_contains_value(&self, rect: &QRectF, value: f64, orientations: i32) -> bool {
        let rect = rect_from_q(rect);
        let mut contains = true;
        if orientations & 1 != 0 {
            contains &=
                rect.left().min(rect.right()) <= value && value <= rect.left().max(rect.right());
        }
        if contains && orientations & 2 != 0 {
            contains &=
                rect.top().min(rect.bottom()) <= value && value <= rect.top().max(rect.bottom());
        }
        contains
    }
}
