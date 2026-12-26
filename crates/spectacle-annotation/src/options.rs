//! Pure options logic ported from `AnnotationOptionsToolBarContents.qml` and
//! `SpectacleWindow::showFontDialog` / `showColorDialog`.

use crate::tools::{OPTION_FILL, OPTION_FONT, OPTION_STROKE, Tool};

/// Commit timer for selected-item option changes (250 ms in QML).
pub const OPTION_COMMIT_DEBOUNCE_MS: u64 = 250;

/// Created by `Timer { interval: 250; onTriggered: selectedItem.commitChanges() }`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitTimer {
    remaining_ms: u64,
    active: bool,
}

impl CommitTimer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn remaining_ms(&self) -> u64 {
        self.remaining_ms
    }

    /// `commitChangesTimer.restart()`.
    pub fn restart(&mut self) {
        self.active = true;
        self.remaining_ms = OPTION_COMMIT_DEBOUNCE_MS;
    }

    /// `commitChangesTimer.stop()` (called when the selected item changes).
    pub fn stop(&mut self) {
        self.active = false;
        self.remaining_ms = 0;
    }

    /// Advances the timer by `elapsed_ms`; returns true when it fires.
    pub fn advance(&mut self, elapsed_ms: u64) -> bool {
        if !self.active {
            return false;
        }
        if elapsed_ms >= self.remaining_ms {
            self.stop();
            true
        } else {
            self.remaining_ms -= elapsed_ms;
            false
        }
    }
}

/// Option widgets in `AnnotationOptionsToolBarContents.qml` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollableOption {
    Stroke,
    Fill,
    Strength,
    Font,
    Number,
    Shadow,
}

impl ScrollableOption {
    /// `active: root.options & AnnotationTool.<X>Option` for the loaders
    /// (shadow is always present in the row, only `visible` is bound).
    pub fn is_active(self, options: u32) -> bool {
        match self {
            Self::Stroke => options & OPTION_STROKE != 0,
            Self::Fill => options & OPTION_FILL != 0,
            Self::Strength => options & crate::tools::OPTION_STRENGTH != 0,
            Self::Font => options & OPTION_FONT != 0,
            Self::Number => options & crate::tools::OPTION_NUMBER != 0,
            Self::Shadow => options & crate::tools::OPTION_SHADOW != 0,
        }
    }
}

/// Stroke width spinbox range: `from: fillLoader.active ? 0 : 1`, `to: 99`.
/// Width 0 is only allowed when the Fill option is active.
pub fn stroke_width_range(has_fill_option: bool) -> (i32, i32) {
    (if has_fill_option { 0 } else { 1 }, 99)
}

/// Number spinbox range: `from: -99`, `to: Math.max(999, number + 1)`.
pub fn number_range(current_number: i32) -> (i32, i32) {
    (-99, 999.max(current_number.saturating_add(1)))
}

/// Strength slider range (`from: 0; to: 1`).
pub fn strength_range() -> (f64, f64) {
    (0.0, 1.0)
}

/// Strip regular style names like KFontChooserDialog (`stripRegularStyleName`):
/// only when the font weight is Normal and the style name is one of
/// Regular/Normal/Book/Roman does it become empty.
pub fn normalize_font_style_name(is_normal_weight: bool, style_name: &str) -> &str {
    if is_normal_weight && matches!(style_name, "Regular" | "Normal" | "Book" | "Roman") {
        ""
    } else {
        style_name
    }
}

/// Formats the Font button label: `"%1pt %2 %3"` when a style name exists,
/// otherwise `"%1pt %2"`.
pub fn font_label(point_size: f64, family: &str, style_name: &str) -> String {
    let size = if point_size.fract() == 0.0 {
        format!("{}", point_size as i64)
    } else {
        format!("{point_size}")
    };
    if style_name.is_empty() {
        format!("{size}pt {family}")
    } else {
        format!("{size}pt {family} {style_name}")
    }
}

/// Color dialog option argument accepted by `SpectacleWindow::showColorDialog`.
pub const COLOR_OPTIONS: [u32; 3] = [OPTION_STROKE, OPTION_FILL, OPTION_FONT];

pub fn is_valid_color_option(option: u32) -> bool {
    COLOR_OPTIONS.contains(&option)
}

/// Which annotation object an option dialog reads from / writes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionTarget {
    Tool,
    SelectedItem,
}

/// Which objects `showFontDialog` / `showColorDialog` mutate on accept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontApplyTargets {
    Tool,
    SelectedItem,
    ToolAndSelected,
}

impl FontApplyTargets {
    pub fn touches_tool(self) -> bool {
        matches!(self, Self::Tool | Self::ToolAndSelected)
    }

    pub fn touches_selected_item(self) -> bool {
        matches!(self, Self::SelectedItem | Self::ToolAndSelected)
    }

    /// Upstream calls `selectedItemWrapper->commitChanges()` in the
    /// SelectedItem and ToolAndSelected branches.
    pub fn commits_selected_item(self) -> bool {
        self.touches_selected_item()
    }
}

/// `showFontDialog`/`showColorDialog` getter selection: Select tool or Text
/// tool with a selected text item read from the selected item; everything
/// else reads from the tool.
pub fn option_target(tool: Tool, selected_item_options: u32) -> OptionTarget {
    if tool == Tool::SelectTool
        || (tool == Tool::TextTool && (selected_item_options & crate::tools::OPTION_TEXT) != 0)
    {
        OptionTarget::SelectedItem
    } else {
        OptionTarget::Tool
    }
}

/// Setter selection in the font/color dialog `fontSelected`/`colorSelected`
/// handlers (same targeting as `AnnotationOptionsToolBarContents`).
pub fn font_apply_targets(tool: Tool, selected_item_options: u32) -> FontApplyTargets {
    if tool == Tool::SelectTool {
        FontApplyTargets::SelectedItem
    } else if tool == Tool::TextTool && (selected_item_options & crate::tools::OPTION_TEXT) != 0 {
        FontApplyTargets::ToolAndSelected
    } else {
        FontApplyTargets::Tool
    }
}

/// Convenience wrapper used by both dialog paths.
pub fn apply_targets(tool: Tool, selected_item_options: u32) -> FontApplyTargets {
    font_apply_targets(tool, selected_item_options)
}

/// Shadow checkbox checked state: TextTool with a selected text item reads
/// from the tool (it is synchronized), otherwise from the selection when
/// `useSelectionOptions` is active, otherwise from the tool.
pub fn shadow_checked(
    tool: Tool,
    selected_item_options: u32,
    tool_shadow: bool,
    selected_shadow: bool,
) -> bool {
    if shadow_sources_text_tool(tool, selected_item_options) {
        tool_shadow
    } else if crate::tools::use_selection_options(tool, selected_item_options) {
        selected_shadow
    } else {
        tool_shadow
    }
}

/// True for the special TextTool + selected TextOption synchronization path.
pub fn shadow_sources_text_tool(tool: Tool, selected_item_options: u32) -> bool {
    tool == Tool::TextTool && (selected_item_options & crate::tools::OPTION_TEXT) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::OPTION_TEXT;

    #[test]
    fn commit_timer_restarts_and_fires_after_250ms() {
        let mut timer = CommitTimer::new();
        assert!(!timer.is_active());
        assert!(!timer.advance(1000));
        timer.restart();
        assert!(timer.is_active());
        assert_eq!(timer.remaining_ms(), 250);
        assert!(!timer.advance(249));
        assert!(timer.is_active());
        timer.restart();
        assert_eq!(timer.remaining_ms(), 250);
        assert!(!timer.advance(100));
        assert!(timer.advance(150));
        assert!(!timer.is_active());
        assert!(!timer.advance(1000));
        timer.restart();
        timer.stop();
        assert!(!timer.is_active());
        assert!(!timer.advance(250));
    }

    #[test]
    fn option_visibility_matches_bit_flags() {
        let all = crate::tools::OPTION_STROKE
            | crate::tools::OPTION_FILL
            | crate::tools::OPTION_STRENGTH
            | crate::tools::OPTION_FONT
            | crate::tools::OPTION_NUMBER
            | crate::tools::OPTION_SHADOW;
        for option in [
            ScrollableOption::Stroke,
            ScrollableOption::Fill,
            ScrollableOption::Strength,
            ScrollableOption::Font,
            ScrollableOption::Number,
            ScrollableOption::Shadow,
        ] {
            assert!(option.is_active(all));
            assert!(!option.is_active(0));
        }
        assert!(ScrollableOption::Stroke.is_active(crate::tools::OPTION_STROKE));
        assert!(!ScrollableOption::Fill.is_active(crate::tools::OPTION_STROKE));
        assert!(ScrollableOption::Shadow.is_active(crate::tools::OPTION_SHADOW));
    }

    #[test]
    fn stroke_width_allows_zero_only_with_fill_option() {
        assert_eq!(stroke_width_range(false), (1, 99));
        assert_eq!(stroke_width_range(true), (0, 99));
    }

    #[test]
    fn number_range_extends_past_999() {
        assert_eq!(number_range(1), (-99, 999));
        assert_eq!(number_range(998), (-99, 999));
        assert_eq!(number_range(999), (-99, 1000));
        assert_eq!(number_range(1500), (-99, 1501));
        assert_eq!(number_range(i32::MAX), (-99, i32::MAX));
    }

    #[test]
    fn strength_range_is_zero_to_one() {
        assert_eq!(strength_range(), (0.0, 1.0));
    }

    #[test]
    fn regular_style_names_are_stripped_only_for_normal_weight() {
        for style in ["Regular", "Normal", "Book", "Roman"] {
            assert_eq!(normalize_font_style_name(true, style), "");
            assert_eq!(normalize_font_style_name(false, style), style);
        }
        assert_eq!(normalize_font_style_name(true, "Bold"), "Bold");
        assert_eq!(normalize_font_style_name(true, "Italic"), "Italic");
        assert_eq!(normalize_font_style_name(true, ""), "");
        assert_eq!(normalize_font_style_name(true, "regular"), "regular");
    }

    #[test]
    fn font_label_matches_qml_format() {
        assert_eq!(font_label(12.0, "Noto Sans", "Bold"), "12pt Noto Sans Bold");
        assert_eq!(font_label(10.0, "DejaVu Sans", ""), "10pt DejaVu Sans");
        assert_eq!(
            font_label(11.5, "Monospace", "Italic"),
            "11.5pt Monospace Italic"
        );
    }

    #[test]
    fn color_dialog_accepts_only_stroke_fill_and_font() {
        assert!(is_valid_color_option(OPTION_STROKE));
        assert!(is_valid_color_option(OPTION_FILL));
        assert!(is_valid_color_option(OPTION_FONT));
        assert!(!is_valid_color_option(crate::tools::OPTION_STRENGTH));
        assert!(!is_valid_color_option(0));
    }

    #[test]
    fn option_target_matches_show_dialog_getters() {
        assert_eq!(
            option_target(Tool::SelectTool, 0),
            OptionTarget::SelectedItem
        );
        assert_eq!(
            option_target(Tool::TextTool, OPTION_TEXT),
            OptionTarget::SelectedItem
        );
        assert_eq!(option_target(Tool::TextTool, 0), OptionTarget::Tool);
        assert_eq!(
            option_target(Tool::RectangleTool, OPTION_TEXT),
            OptionTarget::Tool
        );
        assert_eq!(option_target(Tool::FreehandTool, 0), OptionTarget::Tool);
    }

    #[test]
    fn font_apply_targets_match_dialog_setters() {
        let select = font_apply_targets(Tool::SelectTool, 0);
        assert_eq!(select, FontApplyTargets::SelectedItem);
        assert!(!select.touches_tool());
        assert!(select.touches_selected_item());
        assert!(select.commits_selected_item());

        let text_selected = font_apply_targets(Tool::TextTool, OPTION_TEXT);
        assert_eq!(text_selected, FontApplyTargets::ToolAndSelected);
        assert!(text_selected.touches_tool());
        assert!(text_selected.touches_selected_item());
        assert!(text_selected.commits_selected_item());

        let text_unselected = font_apply_targets(Tool::TextTool, 0);
        assert_eq!(text_unselected, FontApplyTargets::Tool);
        assert!(text_unselected.touches_tool());
        assert!(!text_unselected.touches_selected_item());
        assert!(!text_unselected.commits_selected_item());

        let shape = font_apply_targets(Tool::EllipseTool, OPTION_TEXT);
        assert_eq!(shape, FontApplyTargets::Tool);
    }

    #[test]
    fn shadow_checked_logic_matches_qml() {
        // Text tool with selected text item reads from tool.
        assert!(shadow_checked(Tool::TextTool, OPTION_TEXT, true, false));
        assert!(!shadow_checked(Tool::TextTool, OPTION_TEXT, false, true));
        // Select tool reads from the selected item.
        assert!(shadow_checked(Tool::SelectTool, 0, false, true));
        assert!(!shadow_checked(Tool::SelectTool, 0, true, false));
        // Creation tools read from the tool.
        assert!(shadow_checked(Tool::RectangleTool, 0, true, false));
        assert!(!shadow_checked(Tool::RectangleTool, 0, false, true));
        assert!(shadow_sources_text_tool(Tool::TextTool, OPTION_TEXT));
        assert!(!shadow_sources_text_tool(Tool::TextTool, 0));
        assert!(!shadow_sources_text_tool(Tool::SelectTool, OPTION_TEXT));
    }
}
