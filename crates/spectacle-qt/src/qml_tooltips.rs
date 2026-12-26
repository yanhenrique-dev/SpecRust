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
    }
}
