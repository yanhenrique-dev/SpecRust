//! Annotation toolbar catalog (order, labels, icons, tooltips and modifiers)
//! ported from `AnnotationsToolBarContents.qml`, plus the
//! `AnnotationTool::Tool`/`Option` numeric values from KQuickImageEditor.

/// `AnnotationTool::Option` flag values (KQuickImageEditor 0.7).
pub const OPTION_NO_OPTIONS: u32 = 0;
pub const OPTION_STROKE: u32 = 1;
pub const OPTION_FILL: u32 = 1 << 1;
pub const OPTION_STRENGTH: u32 = 1 << 2;
pub const OPTION_FONT: u32 = 1 << 3;
pub const OPTION_TEXT: u32 = 1 << 4;
pub const OPTION_NUMBER: u32 = 1 << 5;
pub const OPTION_SHADOW: u32 = 1 << 6;
pub const OPTION_GEOMETRY: u32 = 1 << 7;
pub const OPTION_ASPECT_RATIO: u32 = 1 << 8;
pub const OPTION_TRANSLATE: u32 = 1 << 9;
pub const OPTION_RESIZE: u32 = 1 << 10;
pub const OPTION_ROTATE: u32 = 1 << 11;

/// `AnnotationTool::Tool` enum values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Tool {
    NoTool = 0,
    CropTool = 1,
    SelectTool = 2,
    FreehandTool = 3,
    HighlighterTool = 4,
    LineTool = 5,
    ArrowTool = 6,
    RectangleTool = 7,
    EllipseTool = 8,
    BlurTool = 9,
    PixelateTool = 10,
    TextTool = 11,
    NumberTool = 12,
}

impl Tool {
    pub fn as_qt_i32(self) -> i32 {
        self as i32
    }

    pub fn from_qt_i32(value: i32) -> Option<Self> {
        Some(match value {
            0 => Self::NoTool,
            1 => Self::CropTool,
            2 => Self::SelectTool,
            3 => Self::FreehandTool,
            4 => Self::HighlighterTool,
            5 => Self::LineTool,
            6 => Self::ArrowTool,
            7 => Self::RectangleTool,
            8 => Self::EllipseTool,
            9 => Self::BlurTool,
            10 => Self::PixelateTool,
            11 => Self::TextTool,
            12 => Self::NumberTool,
            _ => return None,
        })
    }
}

/// One tool button as built by `AnnotationsToolBarContents.qml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarEntry {
    pub tool: Tool,
    pub text: &'static str,
    pub icon: &'static str,
    /// `extraHelp`: tooltip body shown below the tool name.
    pub extra_help: &'static str,
    /// True when the button's enabled state depends on `undoStackDepth > 0`.
    pub requires_undo_depth: bool,
}

const FREEHAND_HELP: &str = "Shift: Snap to straight lines";
const LINE_HELP: &str = "Shift: Snap to 45 degree increments";
const SHAPE_HELP: &str = "Shift: Snap to diagonal movements\nControl: Resize from center";

const ENTRIES: &[ToolbarEntry] = &[
    ToolbarEntry {
        tool: Tool::NoTool,
        text: "None",
        icon: "transform-browse",
        extra_help: "",
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::CropTool,
        text: "Crop",
        icon: "transform-crop",
        extra_help: "",
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::SelectTool,
        text: "Select",
        icon: "edit-select",
        extra_help: "",
        requires_undo_depth: true,
    },
    ToolbarEntry {
        tool: Tool::FreehandTool,
        text: "Freehand",
        icon: "draw-freehand",
        extra_help: FREEHAND_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::HighlighterTool,
        text: "Highlighter",
        icon: "draw-highlight",
        extra_help: FREEHAND_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::LineTool,
        text: "Line",
        icon: "draw-line",
        extra_help: LINE_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::ArrowTool,
        text: "Arrow",
        icon: "draw-arrow",
        extra_help: LINE_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::RectangleTool,
        text: "Rectangle",
        icon: "draw-rectangle",
        extra_help: SHAPE_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::EllipseTool,
        text: "Ellipse",
        icon: "draw-ellipse",
        extra_help: SHAPE_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::PixelateTool,
        text: "Pixelate",
        icon: "pixelate",
        extra_help: SHAPE_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::BlurTool,
        text: "Blur",
        icon: "blur",
        extra_help: SHAPE_HELP,
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::TextTool,
        text: "Text",
        icon: "draw-text",
        extra_help: "",
        requires_undo_depth: false,
    },
    ToolbarEntry {
        tool: Tool::NumberTool,
        text: "Number",
        icon: "draw-number",
        extra_help: "",
        requires_undo_depth: false,
    },
];

/// Returns the tool buttons in `AnnotationsToolBarContents.qml` order.
/// `show_none_button` mirrors the viewer's "None" button.
pub fn toolbar_entries(show_none_button: bool) -> Vec<ToolbarEntry> {
    ENTRIES
        .iter()
        .copied()
        .filter(|entry| entry.tool != Tool::NoTool || show_none_button)
        .collect()
}

/// Returns just the visible button labels in toolbar order.
pub fn toolbar_texts(show_none_button: bool) -> Vec<&'static str> {
    toolbar_entries(show_none_button)
        .into_iter()
        .map(|entry| entry.text)
        .collect()
}

/// Crop button behavior: in the fullscreen overlay crop is unavailable and
/// falls back to "None"; in the viewer it selects `CropTool`.
pub fn effective_crop_tool(is_fullscreen_capture: bool) -> Tool {
    if is_fullscreen_capture {
        Tool::NoTool
    } else {
        Tool::CropTool
    }
}

/// Select tool is only enabled when the undo stack has entries.
pub fn select_tool_enabled(undo_stack_depth: i32) -> bool {
    undo_stack_depth > 0
}

/// `useSelectionOptions` in `AnnotationOptionsToolBarContents.qml`: when true
/// the option widgets drive the selected item instead of the tool defaults.
pub fn use_selection_options(tool: Tool, selected_item_options: u32) -> bool {
    tool == Tool::SelectTool
        || (tool == Tool::TextTool && (selected_item_options & OPTION_TEXT) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_numeric_values_match_kquickimageeditor_enum() {
        assert_eq!(Tool::NoTool.as_qt_i32(), 0);
        assert_eq!(Tool::CropTool.as_qt_i32(), 1);
        assert_eq!(Tool::SelectTool.as_qt_i32(), 2);
        assert_eq!(Tool::FreehandTool.as_qt_i32(), 3);
        assert_eq!(Tool::HighlighterTool.as_qt_i32(), 4);
        assert_eq!(Tool::LineTool.as_qt_i32(), 5);
        assert_eq!(Tool::ArrowTool.as_qt_i32(), 6);
        assert_eq!(Tool::RectangleTool.as_qt_i32(), 7);
        assert_eq!(Tool::EllipseTool.as_qt_i32(), 8);
        assert_eq!(Tool::BlurTool.as_qt_i32(), 9);
        assert_eq!(Tool::PixelateTool.as_qt_i32(), 10);
        assert_eq!(Tool::TextTool.as_qt_i32(), 11);
        assert_eq!(Tool::NumberTool.as_qt_i32(), 12);
        for value in 0..=12 {
            assert_eq!(Tool::from_qt_i32(value).unwrap().as_qt_i32(), value);
        }
        assert_eq!(Tool::from_qt_i32(13), None);
        assert_eq!(Tool::from_qt_i32(-1), None);
    }

    #[test]
    fn option_flag_bits_match_kquickimageeditor() {
        assert_eq!(OPTION_NO_OPTIONS, 0);
        assert_eq!(OPTION_STROKE, 1);
        assert_eq!(OPTION_FILL, 2);
        assert_eq!(OPTION_STRENGTH, 4);
        assert_eq!(OPTION_FONT, 8);
        assert_eq!(OPTION_TEXT, 16);
        assert_eq!(OPTION_NUMBER, 32);
        assert_eq!(OPTION_SHADOW, 64);
        assert_eq!(OPTION_GEOMETRY, 128);
        assert_eq!(OPTION_ASPECT_RATIO, 256);
        assert_eq!(OPTION_TRANSLATE, 512);
        assert_eq!(OPTION_RESIZE, 1024);
        assert_eq!(OPTION_ROTATE, 2048);
    }

    #[test]
    fn toolbar_order_matches_qml_without_none_button() {
        assert_eq!(
            toolbar_texts(false),
            vec![
                "Crop",
                "Select",
                "Freehand",
                "Highlighter",
                "Line",
                "Arrow",
                "Rectangle",
                "Ellipse",
                "Pixelate",
                "Blur",
                "Text",
                "Number",
            ]
        );
    }

    #[test]
    fn toolbar_order_with_none_button_matches_viewer() {
        assert_eq!(
            toolbar_texts(true),
            vec![
                "None",
                "Crop",
                "Select",
                "Freehand",
                "Highlighter",
                "Line",
                "Arrow",
                "Rectangle",
                "Ellipse",
                "Pixelate",
                "Blur",
                "Text",
                "Number",
            ]
        );
    }

    #[test]
    fn toolbar_icons_help_and_undo_dependency_match_qml() {
        let entries = toolbar_entries(true);
        let by_text = |text: &str| entries.iter().find(|entry| entry.text == text).copied();
        assert_eq!(by_text("None").unwrap().icon, "transform-browse");
        assert_eq!(by_text("Crop").unwrap().icon, "transform-crop");
        let select = by_text("Select").unwrap();
        assert_eq!(select.icon, "edit-select");
        assert!(select.requires_undo_depth);
        assert_eq!(
            by_text("Freehand").unwrap().extra_help,
            "Shift: Snap to straight lines"
        );
        assert_eq!(
            by_text("Highlighter").unwrap().extra_help,
            "Shift: Snap to straight lines"
        );
        assert_eq!(
            by_text("Line").unwrap().extra_help,
            "Shift: Snap to 45 degree increments"
        );
        assert_eq!(
            by_text("Arrow").unwrap().extra_help,
            "Shift: Snap to 45 degree increments"
        );
        for text in ["Rectangle", "Ellipse", "Pixelate", "Blur"] {
            assert_eq!(
                by_text(text).unwrap().extra_help,
                "Shift: Snap to diagonal movements\nControl: Resize from center"
            );
        }
        assert_eq!(by_text("Text").unwrap().icon, "draw-text");
        assert_eq!(by_text("Number").unwrap().icon, "draw-number");
        assert_eq!(by_text("Text").unwrap().extra_help, "");
        assert_eq!(by_text("Number").unwrap().extra_help, "");
        // Only Select depends on undo depth.
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.requires_undo_depth)
                .count(),
            1
        );
    }

    #[test]
    fn crop_tool_is_disabled_in_fullscreen_overlay() {
        assert_eq!(effective_crop_tool(false), Tool::CropTool);
        assert_eq!(effective_crop_tool(true), Tool::NoTool);
    }

    #[test]
    fn select_tool_requires_non_empty_undo_stack() {
        assert!(!select_tool_enabled(0));
        assert!(!select_tool_enabled(-1));
        assert!(select_tool_enabled(1));
        assert!(select_tool_enabled(5));
    }

    #[test]
    fn selection_options_used_for_select_and_selected_text_item() {
        assert!(use_selection_options(Tool::SelectTool, 0));
        assert!(use_selection_options(Tool::TextTool, OPTION_TEXT));
        assert!(!use_selection_options(Tool::TextTool, OPTION_STROKE));
        assert!(!use_selection_options(Tool::RectangleTool, OPTION_TEXT));
        assert!(!use_selection_options(Tool::FreehandTool, 0));
    }
}
