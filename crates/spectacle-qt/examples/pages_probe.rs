//! Selftest offscreen de DialogPage.qml e ViewerPage.qml com backend fake.
fn main() {
    let _app = spectacle_qt::overlay::create_application();
    spectacle_qt::init_qml_module();
    let failures = spectacle_qt::overlay::run_pages_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
