//! Ponte para o selftest C++ do CaptureOverlay offscreen.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("spectacle-qt/overlay_selftest.h");
        fn spectacle_qt_overlay_selftest() -> i32;
        include!("spectacle-qt/pages_selftest.h");
        fn spectacle_qt_pages_selftest() -> i32;
        include!("spectacle-qt/menu_shim.h");
        #[cxx_name = "spectacle_qt_create_application"]
        fn create_application() -> usize;
        #[cxx_name = "spectacle_qt_application_exec"]
        fn application_exec(app: usize) -> i32;
    }
}

pub fn run_overlay_selftest() -> i32 {
    qobject::spectacle_qt_overlay_selftest()
}

pub fn run_pages_selftest() -> i32 {
    qobject::spectacle_qt_pages_selftest()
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
