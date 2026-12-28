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
        qml("CaptureOptions"),
        qml("RecordOptions"),
        qml("ShortcutsTextBox"),
        qml("NewScreenshotToolButton"),
        qml("HelpMenuButton"),
        qml("OptionsHarness"),
        qml("OcrPreferencesDialog"),
        qml("SettingsDialog"),
        qml("GeneralOptionsPage"),
        qml("ImageSaveOptionsPage"),
        qml("VideoSaveOptionsPage"),
        qml("ShortcutsOptionsPage"),
        qml("PlaceholderTable"),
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
    ];

    let mut builder =
        CxxQtBuilder::new_qml_module(QmlModule::new("org.specrust.private").qml_files(qml_files))
            .qt_module("Quick")
            .qt_module("QuickControls2")
            .qt_module("Concurrent")
            .qt_module("Widgets")
            .qt_module("Test")
            .cpp_file("cpp/selection_factory.cpp")
            .cpp_file("cpp/core_factory.cpp")
            .cpp_file(CppFile::from("cpp/capture_window.h"))
            .cpp_file("cpp/capture_window.cpp")
            .cpp_file("cpp/overlay_selftest.cpp")
            .cpp_file("cpp/menu_shim.cpp")
            .cpp_file("cpp/pages_selftest.cpp")
            .cpp_file("cpp/export_shim.cpp")
            .cpp_file("cpp/export_selftest.cpp")
            .cpp_file("cpp/settings_selftest.cpp")
            .cpp_file("cpp/i18n_selftest.cpp")
            .cpp_file("cpp/sys_selftest.cpp")
            .cpp_file("cpp/specrust_debug.cpp")
            .cpp_file("cpp/main_runtime.cpp")
            .cpp_file("cpp/qt_ffi.cpp")
            .cpp_file("cpp/annotation_shim.cpp")
            .cpp_file("cpp/annotation_selftest.cpp")
            .cpp_file("cpp/ocr_shim.cpp")
            .cpp_file("cpp/ocr_selftest.cpp")
            .cpp_file("cpp/recording_shim.cpp")
            .files([
                "src/settings.rs",
                "src/selection.rs",
                "src/geometry.rs",
                "src/core.rs",
                "src/overlay.rs",
                "src/capture_mode_model.rs",
                "src/recording_mode_model.rs",
                "src/inline_message_model.rs",
                "src/i18n.rs",
                "src/menus.rs",
                "src/export_manager.rs",
                "src/ocr_preferences.rs",
                "src/shortcuts_editor.rs",
                "src/main_runtime.rs",
                "src/video_format_model.rs",
                "src/recording.rs",
                "src/qt_ffi.rs",
            ]);
    // Flatpak/Ninja modules instalam em /app/lib (ou multilib) e /app/include.
    for dir in ["/app/lib", "/app/lib/x86_64-linux-gnu", "/app/lib64"] {
        if std::path::Path::new(dir).exists() {
            println!("cargo:rustc-link-search=native={dir}");
        }
    }
    let kf6_kpipewire = [
        "/usr/lib/libKPipeWireRecord.so",
        "/usr/lib/x86_64-linux-gnu/libKPipeWireRecord.so",
        "/usr/lib64/libKPipeWireRecord.so",
        "/app/lib/libKPipeWireRecord.so",
        "/app/lib/x86_64-linux-gnu/libKPipeWireRecord.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && [
            "/usr/include/KPipeWire/pipewirerecord.h",
            "/app/include/KPipeWire/pipewirerecord.h",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).exists());
    if kf6_kpipewire {
        println!("cargo:rustc-link-lib=KPipeWireRecord");
        println!("cargo:rustc-link-lib=KPipeWire");
        builder = unsafe {
            builder.cc_builder(|cc| {
                for include in ["/usr/include/KPipeWire", "/app/include/KPipeWire"] {
                    if std::path::Path::new(include).exists() {
                        cc.include(include);
                    }
                }
                cc.define("SPECRUST_QT_KPIPEWIRE", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KPipeWireRecord nao encontrado; Recorder real sera stub"
        );
    }
    let kquickimageeditor = [
        "/usr/lib/libKQuickImageEditor.so",
        "/usr/lib/x86_64-linux-gnu/libKQuickImageEditor.so",
        "/usr/lib64/libKQuickImageEditor.so",
        "/app/lib/libKQuickImageEditor.so",
        "/app/lib/x86_64-linux-gnu/libKQuickImageEditor.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && [
            "/usr/include/KQuickImageEditor/kquickimageeditor/annotationdocument.h",
            "/app/include/KQuickImageEditor/kquickimageeditor/annotationdocument.h",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).exists());
    if kquickimageeditor {
        println!("cargo:rustc-link-lib=KQuickImageEditor");
        builder = unsafe {
            builder.cc_builder(|cc| {
                for include in [
                    "/usr/include/KQuickImageEditor",
                    "/app/include/KQuickImageEditor",
                ] {
                    if std::path::Path::new(include).exists() {
                        cc.include(include);
                    }
                }
                cc.define("SPECRUST_QT_KQUICKIMAGEEDITOR", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KQuickImageEditor nao encontrado; AnnotationBridge sera stub"
        );
    }
    let tesseract_header = [
        "/usr/include/tesseract/baseapi.h",
        "/app/include/tesseract/baseapi.h",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists());
    let tesseract_pkg = std::process::Command::new("pkg-config")
        .args(["--exists", "tesseract"])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    let tesseract = tesseract_header && (tesseract_pkg || std::path::Path::new("/app").exists());
    if tesseract {
        let mut linked = false;
        if tesseract_pkg
            && let Ok(output) = std::process::Command::new("pkg-config")
                .args(["--libs", "tesseract"])
                .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for token in stdout.split_whitespace() {
                if let Some(lib) = token.strip_prefix("-l") {
                    println!("cargo:rustc-link-lib={lib}");
                    linked = true;
                } else if let Some(dir) = token.strip_prefix("-L") {
                    println!("cargo:rustc-link-search=native={dir}");
                }
            }
        }
        if !linked {
            println!("cargo:rustc-link-lib=tesseract");
            println!("cargo:rustc-link-lib=leptonica");
        }
        builder = unsafe {
            builder.cc_builder(|cc| {
                for include in ["/usr/include/tesseract", "/app/include/tesseract"] {
                    if std::path::Path::new(include).exists() {
                        cc.include(include);
                    }
                }
                cc.define("SPECRUST_QT_TESSERACT", None);
            })
        };
    } else {
        println!("cargo:warning=specrust-qt: Tesseract nao encontrado; OCR sera stub indisponivel");
    }
    let kf6_statusnotifier = [
        "/usr/lib/libKF6StatusNotifierItem.so",
        "/usr/lib/x86_64-linux-gnu/libKF6StatusNotifierItem.so",
        "/usr/lib64/libKF6StatusNotifierItem.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KStatusNotifierItem/kstatusnotifieritem.h")
            .exists();
    if kf6_statusnotifier {
        println!("cargo:rustc-link-lib=KF6StatusNotifierItem");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KStatusNotifierItem");
                cc.define("SPECRUST_QT_KF6_STATUSNOTIFIER", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KStatusNotifierItem nao encontrado; bandeja SNI sera no-op"
        );
    }
    let kf6_window_system = [
        "/usr/lib/libKF6WindowSystem.so",
        "/usr/lib/x86_64-linux-gnu/libKF6WindowSystem.so",
        "/usr/lib64/libKF6WindowSystem.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KWindowSystem/kwaylandextras.h").exists();
    if kf6_window_system {
        println!("cargo:rustc-link-lib=KF6WindowSystem");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KWindowSystem");
                cc.define("SPECRUST_QT_KF6_WINDOWSYSTEM", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KWaylandExtras nao encontrado; xdg_toplevel=region-editor sera no-op"
        );
    }
    let layershellqt = [
        "/usr/lib/libLayerShellQtInterface.so",
        "/usr/lib/x86_64-linux-gnu/libLayerShellQtInterface.so",
        "/usr/lib64/libLayerShellQtInterface.so",
        "/app/lib/libLayerShellQtInterface.so",
        "/app/lib/x86_64-linux-gnu/libLayerShellQtInterface.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && [
            "/usr/include/LayerShellQt/window.h",
            "/app/include/LayerShellQt/window.h",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).exists());
    if layershellqt {
        println!("cargo:rustc-link-lib=LayerShellQtInterface");
        builder = unsafe {
            builder.cc_builder(|cc| {
                for include in ["/usr/include/LayerShellQt", "/app/include/LayerShellQt"] {
                    if std::path::Path::new(include).exists() {
                        cc.include(include);
                    }
                }
                cc.define("SPECRUST_QT_LAYERSHELLQT", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: LayerShellQt nao encontrado; layer overlay sera no-op"
        );
    }
    let kf6_config = [
        "/usr/lib/libKF6ConfigCore.so",
        "/usr/lib/x86_64-linux-gnu/libKF6ConfigCore.so",
        "/usr/lib64/libKF6ConfigCore.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KConfigCore/kconfig.h").exists();
    if kf6_config {
        println!("cargo:rustc-link-lib=KF6ConfigCore");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KConfigCore");
                cc.include("/usr/include/KF6/KConfig");
                cc.define("SPECRUST_QT_KF6_CONFIG", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KConfigCore nao encontrado; persistencia [Annotations] do KQuickImageEditor sera no-op"
        );
    }
    let kf6_coreaddons = [
        "/usr/lib/libKF6CoreAddons.so",
        "/usr/lib/x86_64-linux-gnu/libKF6CoreAddons.so",
        "/usr/lib64/libKF6CoreAddons.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KCoreAddons/kurlmimedata.h").exists();
    if kf6_coreaddons {
        println!("cargo:rustc-link-lib=KF6CoreAddons");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KCoreAddons");
                cc.define("SPECRUST_QT_KF6_COREADDONS", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KCoreAddons/KUrlMimeData nao encontrado; portal DnD sera no-op"
        );
    }
    let kf6_kio = [
        "/usr/lib/libKF6KIOCore.so",
        "/usr/lib/x86_64-linux-gnu/libKF6KIOCore.so",
        "/usr/lib64/libKF6KIOCore.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KIOCore/kio/filecopyjob.h").exists();
    if kf6_kio {
        println!("cargo:rustc-link-lib=KF6KIOCore");
        println!("cargo:rustc-link-lib=KF6KIOGui");
        let kio_widgets = [
            "/usr/lib/libKF6KIOWidgets.so",
            "/usr/lib/x86_64-linux-gnu/libKF6KIOWidgets.so",
            "/usr/lib64/libKF6KIOWidgets.so",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).exists())
            && std::path::Path::new("/usr/include/KF6/KIOWidgets/kopenwithdialog.h").exists();
        if kio_widgets {
            println!("cargo:rustc-link-lib=KF6KIOWidgets");
        }
        println!("cargo:rustc-link-lib=KF6Service");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KIOCore");
                cc.include("/usr/include/KF6/KIOGui");
                cc.include("/usr/include/KF6/KIOWidgets");
                cc.include("/usr/include/KF6/KIO");
                cc.include("/usr/include/KF6/KCoreAddons");
                cc.include("/usr/include/KF6/KConfigCore");
                cc.include("/usr/include/KF6/KService");
                for mkspecs in [
                    "/usr/lib/qt6/mkspecs/linux-g++",
                    "/usr/lib/x86_64-linux-gnu/qt6/mkspecs/linux-g++",
                    "/usr/mkspecs/linux-g++",
                    "/usr/share/qt6/mkspecs/linux-g++",
                ] {
                    if std::path::Path::new(mkspecs).exists() {
                        cc.include(mkspecs);
                    }
                }
                cc.define("SPECRUST_QT_KF6_KIO", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KIO/KRecentDocument nao encontrado; save remoto/recentes serao no-op"
        );
    }
    let kf6_prison = [
        "/usr/lib/libKF6PrisonScanner.so",
        "/usr/lib/x86_64-linux-gnu/libKF6PrisonScanner.so",
        "/usr/lib64/libKF6PrisonScanner.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && [
            "/usr/lib/libKF6Prison.so",
            "/usr/lib/x86_64-linux-gnu/libKF6Prison.so",
            "/usr/lib64/libKF6Prison.so",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/PrisonScanner/Prison/imagescanner.h").exists()
        && std::path::Path::new("/usr/include/KF6/Prison/Prison/barcode.h").exists();
    if kf6_prison {
        println!("cargo:rustc-link-lib=KF6PrisonScanner");
        println!("cargo:rustc-link-lib=KF6Prison");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/Prison");
                cc.include("/usr/include/KF6/PrisonScanner");
                cc.define("SPECRUST_QT_KF6_PRISON", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: Prison/PrisonScanner nao encontrado; leitura de QR sera no-op"
        );
    }
    let kf6_purpose = [
        "/usr/lib/libKF6Purpose.so",
        "/usr/lib/x86_64-linux-gnu/libKF6Purpose.so",
        "/usr/lib64/libKF6Purpose.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/Purpose/purpose/alternativesmodel.h").exists()
        && std::path::Path::new("/usr/include/KF6/PurposeWidgets/purpose/menu.h").exists();
    if kf6_purpose {
        println!("cargo:rustc-link-lib=KF6PurposeWidgets");
        println!("cargo:rustc-link-lib=KF6Purpose");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/Purpose");
                cc.include("/usr/include/KF6/PurposeWidgets");
                cc.define("SPECRUST_QT_KF6_PURPOSE", None);
            })
        };
    } else {
        println!("cargo:warning=specrust-qt: Purpose nao encontrado; compartilhamento sera no-op");
    }
    let kf6_print_support = [
        "/usr/lib/libQt6PrintSupport.so",
        "/usr/lib/x86_64-linux-gnu/libQt6PrintSupport.so",
        "/usr/lib64/libQt6PrintSupport.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && [
            "/usr/include/qt6/QtPrintSupport/QPrintDialog",
            "/usr/include/QtPrintSupport/QPrintDialog",
            "/usr/include/x86_64-linux-gnu/qt6/QtPrintSupport/QPrintDialog",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).exists());
    if kf6_print_support {
        println!("cargo:rustc-link-lib=Qt6PrintSupport");
        builder = unsafe {
            builder.cc_builder(|cc| {
                for include in [
                    "/usr/include/qt6/QtPrintSupport",
                    "/usr/include/QtPrintSupport",
                    "/usr/include/x86_64-linux-gnu/qt6/QtPrintSupport",
                ] {
                    if std::path::Path::new(include).exists() {
                        cc.include(include);
                    }
                }
                cc.define("SPECRUST_QT_PRINTSUPPORT", None);
            })
        };
    } else {
        println!("cargo:warning=specrust-qt: Qt6PrintSupport nao encontrado; impressao sera no-op");
    }
    let kf6_gui_addons = [
        "/usr/lib/libKF6GuiAddons.so",
        "/usr/lib/x86_64-linux-gnu/libKF6GuiAddons.so",
        "/usr/lib64/libKF6GuiAddons.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KGuiAddons/ksystemclipboard.h").exists();
    if kf6_gui_addons {
        println!("cargo:rustc-link-lib=KF6GuiAddons");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KGuiAddons");
                cc.define("SPECRUST_QT_KF6_GUIADDONS", None);
            })
        };
    } else {
        println!("cargo:warning=specrust-qt: KSystemClipboard nao encontrado; usando QClipboard");
    }
    let kf6_notifications = [
        "/usr/lib/libKF6Notifications.so",
        "/usr/lib/x86_64-linux-gnu/libKF6Notifications.so",
        "/usr/lib64/libKF6Notifications.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KNotifications/knotification.h").exists();
    if kf6_notifications {
        println!("cargo:rustc-link-lib=KF6Notifications");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KNotifications");
                cc.define("SPECRUST_QT_KF6_NOTIFICATIONS", None);
            })
        };
    } else {
        println!(
            "cargo:warning=specrust-qt: KNotification nao encontrado; notificacoes serao no-op"
        );
    }
    let kf6_i18n_qml = [
        "/usr/lib/libKF6I18nQml.so",
        "/usr/lib/x86_64-linux-gnu/libKF6I18nQml.so",
        "/usr/lib64/libKF6I18nQml.so",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
        && std::path::Path::new("/usr/include/KF6/KI18nQml/klocalizedqmlcontext.h").exists();
    if kf6_i18n_qml {
        println!("cargo:rustc-link-lib=KF6I18nQml");
        println!("cargo:rustc-link-lib=KF6I18n");
        builder = unsafe {
            builder.cc_builder(|cc| {
                cc.include("/usr/include/KF6");
                cc.include("/usr/include/KF6/KI18nQml");
                cc.include("/usr/include/KF6/KI18n");
                for include in [
                    "/usr/include/qt6/QtQmlIntegration",
                    "/usr/include/QtQmlIntegration",
                    "/usr/include/x86_64-linux-gnu/qt6/QtQmlIntegration",
                ] {
                    if std::path::Path::new(include).exists() {
                        cc.include(include);
                    }
                }
                cc.define("SPECRUST_QT_KF6_I18N", None);
            })
        };
    } else {
        println!("cargo:warning=specrust-qt: KF6I18nQml nao encontrado; usando I18nContext minimo");
    }
    builder.build();
}
