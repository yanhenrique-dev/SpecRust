//! Auditoria MNU-25: tooltips contextuais dos cabeçalhos/botões QML conforme
//! os textos herdados do upstream. Mantém um teste barato que falha se um
//! tooltip importante for removido durante a migração.
#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    const TT_TOOL_BUTTON: &str = include_str!("../qml/TtToolButton.qml");
    const CAPTURE_SETTINGS: &str = include_str!("../qml/CaptureSettingsColumn.qml");
    const RECORDING_SETTINGS: &str = include_str!("../qml/RecordingSettingsColumn.qml");
    const CAPTURE_MODES: &str = include_str!("../qml/CaptureModeButtonsColumn.qml");
    const RECORDING_MODE_BUTTON: &str = include_str!("../qml/RecordingModeMenuButton.qml");
    const GENERAL_OPTIONS: &str = include_str!("../qml/GeneralOptionsPage.qml");
    const ANNOTATION_OPTIONS: &str = include_str!("../qml/AnnotationOptionsToolBarContents.qml");
    const VIEWER_PAGE: &str = include_str!("../qml/ViewerPage.qml");
    const TEXT_CONTEXT_MENU: &str = include_str!("../qml/TextContextMenuConnection.qml");
    const DIALOG_PAGE: &str = include_str!("../qml/DialogPage.qml");
    const INLINE_MESSAGE_LIST: &str = include_str!("../qml/InlineMessageList.qml");
    const IMAGE_SAVE_PAGE: &str = include_str!("../qml/ImageSaveOptionsPage.qml");
    const VIDEO_SAVE_PAGE: &str = include_str!("../qml/VideoSaveOptionsPage.qml");
    const SHORTCUTS_OPTIONS: &str = include_str!("../qml/ShortcutsOptionsPage.qml");
    const CAPTURE_OVERLAY: &str = include_str!("../qml/CaptureOverlay.qml");
    const SCREENSHOT_VIEW: &str = include_str!("../qml/ScreenshotView.qml");
    const RECORDING_VIEW: &str = include_str!("../qml/RecordingView.qml");
    const OCR_ACTION: &str = include_str!("../qml/OcrAction.qml");
    const EXPORT_MENU_BUTTON: &str = include_str!("../qml/ExportMenuButton.qml");
    const HELP_MENU_BUTTON: &str = include_str!("../qml/HelpMenuButton.qml");
    const OPTIONS_MENU_BUTTON: &str = include_str!("../qml/OptionsMenuButton.qml");
    const RECORDING_MODE_MENU_BUTTON: &str = include_str!("../qml/RecordingModeMenuButton.qml");
    const SCREENSHOT_MODE_MENU_BUTTON: &str = include_str!("../qml/ScreenshotModeMenuButton.qml");

    #[test]
    fn tool_buttons_and_mode_buttons_expose_tooltips() {
        assert!(TT_TOOL_BUTTON.contains("QQC.ToolTip.text: text"));
        assert!(TT_TOOL_BUTTON.contains("display === QQC.ToolButton.IconOnly"));
        assert!(CAPTURE_MODES.contains("QQC.ToolTip.text: model.shortcuts"));
        assert!(CAPTURE_MODES.contains("model.shortcuts.length > 0"));
        assert!(
            RECORDING_MODE_BUTTON.contains("This feature is not supported on the current platform")
        );
    }

    #[test]
    fn settings_headers_and_buttons_keep_upstream_tooltips() {
        for needle in [
            "Show the mouse cursor in the screenshot image.",
            "Show the window title bar and border when taking a screenshot of a window.",
            "Show the window shadow when taking a screenshot of a window.",
            "Quit Spectacle after manually saving or copying the image.",
            "Wait for a mouse click before capturing the screenshot image.",
        ] {
            assert!(CAPTURE_SETTINGS.contains(needle), "missing {needle}");
        }
        for needle in [
            "Show the mouse cursor in the screen recording.",
            "Include the audio that is currently playing on the system in the recording.",
            "Include audio from the default microphone in the recording.",
        ] {
            assert!(RECORDING_SETTINGS.contains(needle), "missing {needle}");
        }
        assert!(GENERAL_OPTIONS.contains(
            "Spectacle will close after text extraction and automatic saving will be skipped."
        ));
        assert!(GENERAL_OPTIONS.contains("Please install the required packages:"));
    }

    #[test]
    fn accessibility_and_native_text_rendering_contracts() {
        for needle in [
            "Accessible.role: Accessible.Button",
            "Accessible.name: text",
            "Accessible.description: QQC.ToolTip.text",
        ] {
            assert!(TT_TOOL_BUTTON.contains(needle), "missing {needle}");
        }
        assert!(INLINE_MESSAGE_LIST.contains("Accessible.role: Accessible.AlertMessage"));
        assert!(INLINE_MESSAGE_LIST.contains("Accessible.name: model.text"));
        assert!(DIALOG_PAGE.contains("focus: true"));
        assert!(DIALOG_PAGE.contains("Accessible.role: Accessible.ButtonMenu"));
        assert!(DIALOG_PAGE.contains("Accessible.name: text"));
        assert!(DIALOG_PAGE.contains("LayoutMirroring.enabled"));
        assert!(VIEWER_PAGE.contains("LayoutMirroring.enabled"));
        assert!(CAPTURE_OVERLAY.contains("LayoutMirroring.enabled"));
        assert!(IMAGE_SAVE_PAGE.contains("elide: Text.ElideRight"));
        assert!(IMAGE_SAVE_PAGE.contains("elide: Text.ElideMiddle"));
        assert!(VIDEO_SAVE_PAGE.contains("elide: Text.ElideMiddle"));
        assert!(GENERAL_OPTIONS.contains("wrapMode: Text.WordWrap"));
        assert!(SHORTCUTS_OPTIONS.contains("wrapMode: Text.WordWrap"));
        assert!(TT_TOOL_BUTTON.contains("QmlUtils.iconTextButtonHeight"));
        assert!(RECORDING_SETTINGS.contains(
            "Accessible.description: root.audioSupported ? \"\" : audioUnsupportedMessage.text"
        ));
        assert!(RECORDING_SETTINGS.contains("The selected video format does not support audio."));
    }

    #[test]
    fn annotation_and_viewer_tooltips_and_text_context_menu_are_present() {
        for needle in [
            "Stroke Width",
            "Stroke Color",
            "Fill Color",
            "The strength of the effect.",
            "Font Color",
            "Number for number annotations",
        ] {
            assert!(ANNOTATION_OPTIONS.contains(needle), "missing {needle}");
        }
        assert!(VIEWER_PAGE.contains("Image Zoom"));
        assert!(TEXT_CONTEXT_MENU.contains("event.button === Qt.RightButton"));
        assert!(TEXT_CONTEXT_MENU.contains("TextContextMenu.popup(target)"));
        assert!(OCR_ACTION.contains("SpectacleCore.ocrStatus !== 1"));
        assert!(VIEWER_PAGE.contains("SpectacleCore.ocrAvailable"));
    }

    #[test]
    fn viewer_layout_transitions_drag_zoom_and_dnd_contracts() {
        for needle in [
            "LayoutMirroring.childrenInherit: true",
            "AnchorChanges",
            "AnchorAnimation",
            "SequentialAnimation",
            "PropertyAction",
            "Easing.OutCubic",
            "viewerZoomInShortcut",
            "viewerZoomOutShortcut",
            "StandardKey.ZoomIn",
            "StandardKey.ZoomOut",
            "TextContextMenuConnection",
        ] {
            assert!(VIEWER_PAGE.contains(needle), "ViewerPage missing {needle}");
        }
        for needle in [
            "viewerScreenshotMouseArea",
            "contextWindow.startDrag()",
            "Qt.ClosedHandCursor",
            "Qt.OpenHandCursor",
            "WheelHandler",
            "Qt.ControlModifier",
            "angleDelta.x >= 120 || angleDelta.y >= 120",
            "angleDelta.x <= -120 || angleDelta.y <= -120",
            "PinchHandler",
            "onScaleChanged",
            "CropTool",
            "viewerCropHint",
            "viewerScreenshotWheelHandler",
            "viewerScreenshotPinchHandler",
        ] {
            assert!(
                SCREENSHOT_VIEW.contains(needle),
                "ScreenshotView missing {needle}"
            );
        }
        assert!(RECORDING_VIEW.contains("contextWindow.startDrag()"));
        assert!(RECORDING_VIEW.contains("root.togglePlay()"));
        assert!(RECORDING_VIEW.contains("viewerRecordingMouseArea"));
    }

    #[test]
    fn menu_buttons_expose_buttonmenu_role_and_down_state() {
        for (name, source) in [
            ("ExportMenuButton", EXPORT_MENU_BUTTON),
            ("HelpMenuButton", HELP_MENU_BUTTON),
            ("OptionsMenuButton", OPTIONS_MENU_BUTTON),
            ("RecordingModeMenuButton", RECORDING_MODE_MENU_BUTTON),
            ("ScreenshotModeMenuButton", SCREENSHOT_MODE_MENU_BUTTON),
        ] {
            assert!(
                source.contains("Accessible.role: Accessible.ButtonMenu"),
                "{name} missing ButtonMenu role"
            );
            assert!(
                source.contains("down: pressed || "),
                "{name} missing down binding"
            );
            assert!(source.contains(".popup(this)"), "{name} missing popup");
        }
    }

    #[test]
    fn editable_fields_wire_text_context_menu_connections() {
        assert!(IMAGE_SAVE_PAGE.matches("TextContextMenuConnection").count() >= 2);
        assert!(VIDEO_SAVE_PAGE.matches("TextContextMenuConnection").count() >= 2);
        assert!(SHORTCUTS_OPTIONS.contains("TextContextMenuConnection"));
        assert!(include_str!("../qml/DelaySpinBox.qml").contains("TextContextMenuConnection"));
        assert!(
            ANNOTATION_OPTIONS
                .matches("TextContextMenuConnection")
                .count()
                >= 2
        );
    }
}
