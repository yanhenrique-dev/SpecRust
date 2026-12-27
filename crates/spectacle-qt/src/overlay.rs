//! Ponte para o selftest C++ do CaptureOverlay offscreen.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("spectacle-qt/cpp/overlay_selftest.h");
        fn spectacle_qt_overlay_selftest() -> i32;
        include!("spectacle-qt/cpp/pages_selftest.h");
        fn spectacle_qt_pages_selftest() -> i32;
        include!("spectacle-qt/cpp/annotation_selftest.h");
        fn spectacle_qt_annotation_selftest() -> i32;
        fn spectacle_qt_annotation_session_check() -> i32;
        include!("spectacle-qt/cpp/ocr_selftest.h");
        fn spectacle_qt_ocr_selftest() -> i32;
        include!("spectacle-qt/cpp/export_selftest.h");
        fn spectacle_qt_export_selftest() -> i32;
        include!("spectacle-qt/cpp/settings_selftest.h");
        fn spectacle_qt_settings_selftest() -> i32;
        include!("spectacle-qt/cpp/i18n_selftest.h");
        fn spectacle_qt_i18n_selftest() -> i32;
        include!("spectacle-qt/cpp/sys_selftest.h");
        fn spectacle_qt_sys_selftest() -> i32;
        include!("spectacle-qt/cpp/menu_shim.h");
        #[cxx_name = "spectacle_qt_create_application"]
        fn create_application() -> usize;
        #[cxx_name = "spectacle_qt_application_exec"]
        fn application_exec(app: usize) -> i32;
    }

    // Funções Rust chamadas pelo shim C++ de CaptureWindow (config [ViewerWindow]).
    extern "Rust" {
        #[cxx_name = "spectacle_qt_viewer_window_size"]
        fn viewer_window_size(
            screen_width: i32,
            screen_height: i32,
            width: &mut i32,
            height: &mut i32,
        ) -> bool;
        #[cxx_name = "spectacle_qt_store_viewer_window_size"]
        fn store_viewer_window_size(screen_width: i32, screen_height: i32, width: i32, height: i32);
    }
}

pub fn viewer_window_size(
    screen_width: i32,
    screen_height: i32,
    width: &mut i32,
    height: &mut i32,
) -> bool {
    match crate::config::viewer_window_size(screen_width, screen_height) {
        Some((w, h)) => {
            *width = w;
            *height = h;
            true
        }
        None => false,
    }
}

pub fn store_viewer_window_size(screen_width: i32, screen_height: i32, width: i32, height: i32) {
    crate::config::store_viewer_window_size(screen_width, screen_height, width, height);
}

pub fn run_overlay_selftest() -> i32 {
    qobject::spectacle_qt_overlay_selftest()
}

pub fn run_pages_selftest() -> i32 {
    qobject::spectacle_qt_pages_selftest()
}

pub fn run_export_selftest() -> i32 {
    qobject::spectacle_qt_export_selftest()
}

pub fn run_settings_selftest() -> i32 {
    qobject::spectacle_qt_settings_selftest()
}

pub fn run_i18n_selftest() -> i32 {
    qobject::spectacle_qt_i18n_selftest()
}

pub fn run_sys_selftest() -> i32 {
    qobject::spectacle_qt_sys_selftest()
}

pub fn run_annotation_selftest() -> i32 {
    qobject::spectacle_qt_annotation_selftest()
}

pub fn run_annotation_session_check() -> i32 {
    qobject::spectacle_qt_annotation_session_check()
}

pub fn run_ocr_selftest() -> i32 {
    qobject::spectacle_qt_ocr_selftest()
}

/// Cria o `QApplication` do processo (necessário para `QMenu`/Widgets) via
/// shim C++. O armazenamento de `argv` vaza de propósito para a vida do
/// processo. Retorna o ponteiro opaco para `exec_application`.
pub fn create_application() -> usize {
    qobject::create_application()
}

/// Executa o event loop do `QApplication` criado por `create_application`.
pub fn exec_application(app: usize) -> i32 {
    qobject::application_exec(app)
}
