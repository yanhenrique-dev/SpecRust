//! Selftest SYS-16/17/19/21/23 (sessão, activation token, tema, logging, ícone).
fn main() {
    let _app = spectacle_qt::overlay::create_application();
    spectacle_qt::init_qml_module();
    let failures = spectacle_qt::overlay::run_sys_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
