//! Ponte para o selftest C++ do CaptureOverlay offscreen.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("spectacle-qt/overlay_selftest.h");
        fn spectacle_qt_overlay_selftest() -> i32;
        include!("spectacle-qt/pages_selftest.h");
        fn spectacle_qt_pages_selftest() -> i32;
    }
}

pub fn run_overlay_selftest() -> i32 {
    qobject::spectacle_qt_overlay_selftest()
}

pub fn run_pages_selftest() -> i32 {
    qobject::spectacle_qt_pages_selftest()
}
