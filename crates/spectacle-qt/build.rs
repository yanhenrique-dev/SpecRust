use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("org.kde.spectacle.private")
            .qml_file("qml/SettingsHarness.qml")
            .qml_file("qml/SelectionHarness.qml"),
    )
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .cpp_file("qlocale_shim.cpp")
    .cpp_file("selection_factory.cpp")
    .files(["src/settings.rs", "src/selection.rs"])
    .build();
}
