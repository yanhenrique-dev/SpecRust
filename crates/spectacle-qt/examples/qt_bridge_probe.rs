//! Executa um harness QML do módulo `org.kde.spectacle.private` em modo offscreen.
//! Uso: cargo run -q -p spectacle-qt --example qt_bridge_probe -- <SettingsHarness|SelectionHarness>
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

fn main() {
    let harness = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "SettingsHarness".to_owned());
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    spectacle_qt::init_qml_module();
    if let Some(engine) = engine.as_mut() {
        let url = format!("qrc:/qt/qml/org/kde/spectacle/private/qml/{harness}.qml");
        engine.load(&QUrl::from(url.as_str()));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
