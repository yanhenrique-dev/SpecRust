//! Selftest offscreen do SettingsDialog (Preferências F7.4).
fn main() {
    let _app = spectacle_qt::overlay::create_application();
    spectacle_qt::init_qml_module();
    let failures = spectacle_qt::overlay::run_settings_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
