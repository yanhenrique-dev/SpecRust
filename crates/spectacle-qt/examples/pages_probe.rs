//! Selftest offscreen de DialogPage.qml e ViewerPage.qml com backend fake.
fn main() {
    let _app = cxx_qt_lib::QGuiApplication::new();
    spectacle_qt::init_qml_module();
    let failures = spectacle_qt::overlay::run_pages_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
