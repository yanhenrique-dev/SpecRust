//! Selftest offscreen de I18N (pt_BR + 58 catálogos + RTL + troca de idioma).
fn main() {
    let _app = specrust_qt::overlay::create_application();
    specrust_qt::init_qml_module();
    let failures = specrust_qt::overlay::run_i18n_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
