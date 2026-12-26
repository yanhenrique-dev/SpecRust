//! Pure annotation core for the Rust migration (F6): the Spectacle-owned
//! decisions around KQuickImageEditor annotation editing — debounced export
//! sync, toolbar catalog/order, tool option ranges and targeting rules, font
//! style normalization and viewer zoom math.
//!
//! Vector drawing, undo stacks and tools themselves live in KQuickImageEditor;
//! the Qt shell connects the annotation document to these helpers.
#![forbid(unsafe_code)]

pub mod options;
pub mod sync;
pub mod tools;
pub mod zoom;

pub use options::{
    COLOR_OPTIONS, CommitTimer, FontApplyTargets, OPTION_COMMIT_DEBOUNCE_MS, OptionTarget,
    ScrollableOption, apply_targets, font_apply_targets, font_label, is_valid_color_option,
    normalize_font_style_name, number_range, option_target, shadow_checked,
    shadow_sources_text_tool, strength_range, stroke_width_range,
};
pub use sync::{ANNOTATION_SYNC_DEBOUNCE_MS, AnnotationSyncState, SyncAction};
pub use tools::{
    OPTION_ASPECT_RATIO, OPTION_FILL, OPTION_FONT, OPTION_GEOMETRY, OPTION_NO_OPTIONS,
    OPTION_NUMBER, OPTION_RESIZE, OPTION_ROTATE, OPTION_SHADOW, OPTION_STRENGTH, OPTION_STROKE,
    OPTION_TEXT, OPTION_TRANSLATE, Tool, ToolbarEntry, effective_crop_tool, select_tool_enabled,
    toolbar_entries, toolbar_texts, use_selection_options,
};
pub use zoom::{MAX_ZOOM, ZoomState};
