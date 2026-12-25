//! Executa o selftest offscreen do CaptureOverlay real (QML + CaptureWindow +
//! eventFilter C++ + SelectionEditor Rust). Código de saída = nº de falhas.
fn main() {
    let _app = cxx_qt_lib::QGuiApplication::new();
    spectacle_qt::init_qml_module();
    let failures = spectacle_qt::overlay::run_overlay_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
