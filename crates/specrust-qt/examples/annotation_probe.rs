//! Selftest offscreen da F6.1: AnnotationBridge/syncExportImage e toolbar de
//! anotações (KQuickImageEditor real + QML).
fn main() {
    let _app = specrust_qt::overlay::create_application();
    specrust_qt::init_qml_module();
    let failures = if std::env::var_os("SPECRUST_ANNOTATION_SESSION_CHECK").is_some() {
        specrust_qt::overlay::run_annotation_session_check()
    } else {
        specrust_qt::overlay::run_annotation_selftest()
    };
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
