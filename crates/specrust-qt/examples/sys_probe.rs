//! Selftest SYS-16/17/19/21/23 (sessão, activation token, tema, logging, ícone).
fn main() {
    let _app = specrust_qt::overlay::create_application();
    specrust_qt::init_qml_module();
    let failures = specrust_qt::overlay::run_sys_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
