//! Selftest offscreen da F6.1: AnnotationBridge/syncExportImage e toolbar de
//! anotações (KQuickImageEditor real + QML).
fn main() {
    let _app = spectacle_qt::overlay::create_application();
    spectacle_qt::init_qml_module();
    let failures = if std::env::var_os("SPECTACLE_ANNOTATION_SESSION_CHECK").is_some() {
        spectacle_qt::overlay::run_annotation_session_check()
    } else {
        spectacle_qt::overlay::run_annotation_selftest()
    };
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
