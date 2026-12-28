//! Selftest offscreen da F6.1: OCR (Tesseract real + fake determinístico),
//! idiomas/fallback, inline messages, clipboard e notificação ocrTextExtracted.
fn main() {
    let _app = specrust_qt::overlay::create_application();
    specrust_qt::init_qml_module();
    let failures = specrust_qt::overlay::run_ocr_selftest();
    std::process::exit(if failures == 0 { 0 } else { 1 });
}
