use cxx_qt_build::{CppFile, CxxQtBuilder, QmlFile, QmlModule};

fn qml(name: &str) -> QmlFile {
    QmlFile::from(format!("qml/{name}.qml"))
}

fn singleton(name: &str) -> QmlFile {
    qml(name).singleton(true)
}

fn main() {
    let qml_files = vec![
        // Harnesses de teste offscreen
        qml("SettingsHarness"),
        qml("SelectionHarness"),
        qml("GeometryHarness"),
        qml("ModelsHarness"),
        // Overlay real portado de src/Gui (F3)
        qml("CaptureOverlay"),
        qml("AnimatedLoader"),
        qml("AnnotationEditor"),
        qml("AnnotationsToolBarContents"),
        qml("AnnotationOptionsToolBarContents"),
        qml("TextContextMenuConnection"),
        qml("Handle"),
        qml("Magnifier"),
        qml("DashedOutline"),
        qml("Outline"),
        qml("SizeLabel"),
        qml("FloatingBackground"),
        qml("FloatingToolBar"),
        qml("ButtonGrid"),
        qml("TtToolButton"),
        qml("UndoRedoGroup"),
        qml("AcceptAction"),
        qml("CancelAction"),
        qml("SaveAction"),
        qml("SaveAsAction"),
        qml("CopyImageAction"),
        qml("OcrAction"),
        qml("RecordAction"),
        qml("ExportMenuButton"),
        qml("OptionsMenuButton"),
        qml("ScreenshotModeMenuButton"),
        qml("RecordingModeMenuButton"),
        // Páginas de diálogo e viewer (F3)
        qml("EmptyPage"),
        qml("InlineMessageList"),
        qml("CaptureModeButtonsColumn"),
        qml("CaptureSettingsColumn"),
        qml("DelaySpinBox"),
        qml("RecordingModeButtonsColumn"),
        qml("RecordingSettingsColumn"),
        qml("DialogPage"),
        qml("ViewerPage"),
        qml("ScreenshotView"),
        qml("RecordingView"),
        qml("CopyLocationAction"),
        qml("EditAction"),
        // Singletons QML (utilitários e stubs de menus)
        singleton("QmlUtils"),
        singleton("ExportMenu"),
        singleton("OptionsMenu"),
        singleton("HelpMenu"),
        singleton("ScreenshotModeMenu"),
        singleton("RecordingModeMenu"),
        singleton("TextContextMenu"),
    ];

    CxxQtBuilder::new_qml_module(QmlModule::new("org.kde.spectacle.private").qml_files(qml_files))
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .cpp_file("qlocale_shim.cpp")
        .cpp_file("selection_factory.cpp")
        .cpp_file("core_factory.cpp")
        .cpp_file(CppFile::from("capture_window.h"))
        .cpp_file("capture_window.cpp")
        .cpp_file("overlay_selftest.cpp")
        .cpp_file("pages_selftest.cpp")
        .files([
            "src/settings.rs",
            "src/selection.rs",
            "src/geometry.rs",
            "src/core.rs",
            "src/overlay.rs",
            "src/capture_mode_model.rs",
            "src/recording_mode_model.rs",
            "src/inline_message_model.rs",
        ])
        .build();
}
