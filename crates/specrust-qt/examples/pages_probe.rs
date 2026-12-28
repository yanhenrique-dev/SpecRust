//! Selftest offscreen de DialogPage.qml e ViewerPage.qml com backend fake.
fn main() {
    let _app = specrust_qt::overlay::create_application();
    specrust_qt::init_qml_module();
    let failures = specrust_qt::overlay::run_pages_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
