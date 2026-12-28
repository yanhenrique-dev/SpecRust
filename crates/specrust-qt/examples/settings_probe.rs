//! Selftest offscreen do SettingsDialog (Preferências F7.4).
fn main() {
    let _app = specrust_qt::overlay::create_application();
    specrust_qt::init_qml_module();
    let failures = specrust_qt::overlay::run_settings_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
