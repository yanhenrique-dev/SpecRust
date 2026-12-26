//! `SpectacleCore::autoExportActions` and post-export decisions ported as
//! pure functions (start mode × CLI flags × settings × clipboard group).

use spectacle_config::ClipboardGroup;
use spectacle_domain::ExportAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMode {
    Gui,
    Background,
    Dbus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CliExportOptions {
    /// `-o/--output` set by the user.
    pub output: bool,
    /// `-c/--copy-image`.
    pub copy_image: bool,
    /// `-C/--copy-path`.
    pub copy_path: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoExportSettings {
    pub video_mode: bool,
    pub auto_save_image: bool,
    pub clipboard_group: ClipboardGroup,
}

/// Port of `SpectacleCore::autoExportActions()`.
pub fn auto_export_actions(
    start_mode: StartMode,
    cli: CliExportOptions,
    settings: AutoExportSettings,
) -> ExportAction {
    let mut save = (start_mode != StartMode::Gui && cli.output) || settings.video_mode;
    let mut copy_image = cli.copy_image && !settings.video_mode;
    let mut copy_path = cli.copy_path;
    if start_mode != StartMode::Background {
        save |= settings.auto_save_image;
        copy_image |= settings.clipboard_group == ClipboardGroup::PostScreenshotCopyImage
            && !settings.video_mode;
        copy_path |= settings.clipboard_group == ClipboardGroup::PostScreenshotCopyLocation;
    }
    let mut actions = ExportAction::NONE;
    if start_mode == StartMode::Gui {
        if save {
            actions |= ExportAction::SAVE;
        }
        if copy_image {
            actions |= ExportAction::COPY_IMAGE;
        }
    } else {
        // In background/DBus ensure either save or copy image is enabled.
        let save_or_fallback = save || !copy_image;
        if save_or_fallback {
            actions |= ExportAction::SAVE;
        }
        if !save_or_fallback || copy_image {
            actions |= ExportAction::COPY_IMAGE;
        }
    }
    if actions.contains(ExportAction::SAVE) && copy_path {
        actions |= ExportAction::COPY_PATH;
    }
    actions
}

/// C++ `exportImage`: copy path also happens after a successful save when
/// `clipboardGroup == PostScreenshotCopyLocation`.
pub const fn should_copy_path(
    actions: ExportAction,
    saved: bool,
    clipboard_group: ClipboardGroup,
) -> bool {
    actions.contains(ExportAction::COPY_PATH)
        || (saved && matches!(clipboard_group, ClipboardGroup::PostScreenshotCopyLocation))
}

/// Port of the `m_ocrExportInProgress` adjustments in the
/// `SelectionEditor::accepted` handler (`SpectacleCore.cpp`):
/// CopyImage is always dropped for OCR; with `closeAfterOcr` Save and
/// CopyPath are also dropped (skips auto-save/copy location).
pub const fn adjust_actions_for_ocr_export(
    actions: ExportAction,
    close_after_ocr: bool,
) -> ExportAction {
    let mut result = actions.without(ExportAction::COPY_IMAGE);
    if close_after_ocr {
        result = result
            .without(ExportAction::SAVE)
            .without(ExportAction::COPY_PATH);
    }
    result
}

/// `SpectacleCore` `quitAfterSaveCopyExport` rule.
pub const fn should_quit_after_export(
    actions: ExportAction,
    quit_after_save_copy_export: bool,
) -> bool {
    actions.intersects(ExportAction::ANY_ACTION)
        && actions.contains(ExportAction::USER_ACTION)
        && quit_after_save_copy_export
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> AutoExportSettings {
        AutoExportSettings {
            video_mode: false,
            auto_save_image: false,
            clipboard_group: ClipboardGroup::PostScreenshotDoNothing,
        }
    }

    #[test]
    fn gui_defaults_to_nothing() {
        let actions = auto_export_actions(StartMode::Gui, CliExportOptions::default(), base());
        assert_eq!(actions, ExportAction::NONE);
    }

    #[test]
    fn gui_uses_settings_for_autosave_and_clipboard_group() {
        let mut settings = base();
        settings.auto_save_image = true;
        settings.clipboard_group = ClipboardGroup::PostScreenshotCopyImage;
        let actions = auto_export_actions(StartMode::Gui, CliExportOptions::default(), settings);
        assert_eq!(actions, ExportAction::SAVE | ExportAction::COPY_IMAGE);
        assert!(!actions.contains(ExportAction::COPY_PATH));

        settings.clipboard_group = ClipboardGroup::PostScreenshotCopyLocation;
        let actions = auto_export_actions(StartMode::Gui, CliExportOptions::default(), settings);
        assert_eq!(actions, ExportAction::SAVE | ExportAction::COPY_PATH);
    }

    #[test]
    fn gui_cli_copy_flags_apply() {
        let actions = auto_export_actions(
            StartMode::Gui,
            CliExportOptions {
                output: true,
                copy_image: true,
                copy_path: true,
            },
            base(),
        );
        // In GUI mode --output does not force Save (only copy flags do).
        assert_eq!(actions, ExportAction::COPY_IMAGE);
    }

    #[test]
    fn background_without_flags_always_saves() {
        let actions =
            auto_export_actions(StartMode::Background, CliExportOptions::default(), base());
        assert_eq!(actions, ExportAction::SAVE);
        // Background ignores autosave/clipboard settings.
        let mut settings = base();
        settings.auto_save_image = true;
        settings.clipboard_group = ClipboardGroup::PostScreenshotCopyImage;
        let actions =
            auto_export_actions(StartMode::Background, CliExportOptions::default(), settings);
        assert_eq!(actions, ExportAction::SAVE);
    }

    #[test]
    fn background_copy_image_only_does_not_force_save() {
        let actions = auto_export_actions(
            StartMode::Background,
            CliExportOptions {
                output: false,
                copy_image: true,
                copy_path: false,
            },
            base(),
        );
        assert_eq!(actions, ExportAction::COPY_IMAGE);
        assert!(!actions.contains(ExportAction::SAVE));
    }

    #[test]
    fn background_output_and_copy_path_require_save() {
        let actions = auto_export_actions(
            StartMode::Background,
            CliExportOptions {
                output: true,
                copy_image: true,
                copy_path: true,
            },
            base(),
        );
        assert_eq!(
            actions,
            ExportAction::SAVE | ExportAction::COPY_IMAGE | ExportAction::COPY_PATH
        );
        // --copy-path alone without save on background forces save and keeps copy path.
        let actions = auto_export_actions(
            StartMode::Background,
            CliExportOptions {
                output: false,
                copy_image: false,
                copy_path: true,
            },
            base(),
        );
        assert_eq!(actions, ExportAction::SAVE | ExportAction::COPY_PATH);
    }

    #[test]
    fn dbus_matches_background_but_uses_settings_and_output() {
        let mut settings = base();
        settings.auto_save_image = true;
        settings.clipboard_group = ClipboardGroup::PostScreenshotCopyImage;
        let actions = auto_export_actions(StartMode::Dbus, CliExportOptions::default(), settings);
        assert_eq!(actions, ExportAction::SAVE | ExportAction::COPY_IMAGE);
        let actions = auto_export_actions(StartMode::Dbus, CliExportOptions::default(), base());
        assert_eq!(actions, ExportAction::SAVE);
    }

    #[test]
    fn video_mode_forces_save_and_disables_image_copy() {
        let mut settings = base();
        settings.video_mode = true;
        settings.clipboard_group = ClipboardGroup::PostScreenshotCopyImage;
        let actions = auto_export_actions(
            StartMode::Gui,
            CliExportOptions {
                output: false,
                copy_image: true,
                copy_path: true,
            },
            settings,
        );
        assert_eq!(actions, ExportAction::SAVE | ExportAction::COPY_PATH);
    }

    #[test]
    fn copy_path_after_save_and_quit_rules() {
        assert!(should_copy_path(
            ExportAction::SAVE,
            true,
            ClipboardGroup::PostScreenshotCopyLocation
        ));
        assert!(!should_copy_path(
            ExportAction::SAVE,
            false,
            ClipboardGroup::PostScreenshotCopyLocation
        ));
        assert!(should_copy_path(
            ExportAction::SAVE | ExportAction::COPY_PATH,
            false,
            ClipboardGroup::PostScreenshotDoNothing
        ));
        assert!(!should_quit_after_export(
            ExportAction::SAVE | ExportAction::COPY_IMAGE,
            true
        ));
        assert!(should_quit_after_export(
            ExportAction::SAVE | ExportAction::USER_ACTION,
            true
        ));
        assert!(!should_quit_after_export(
            ExportAction::SAVE | ExportAction::USER_ACTION,
            false
        ));
        assert!(!should_quit_after_export(ExportAction::USER_ACTION, true));
    }

    #[test]
    fn ocr_normal_export_drops_copy_image_but_keeps_save_and_copy_path() {
        let actions = ExportAction::SAVE | ExportAction::COPY_PATH | ExportAction::COPY_IMAGE;
        assert_eq!(
            adjust_actions_for_ocr_export(actions, false),
            ExportAction::SAVE | ExportAction::COPY_PATH
        );
        assert_eq!(
            adjust_actions_for_ocr_export(ExportAction::COPY_IMAGE, false),
            ExportAction::NONE
        );
    }

    #[test]
    fn close_after_ocr_drops_save_copy_path_and_copy_image() {
        let actions = ExportAction::SAVE
            | ExportAction::SAVE_AS
            | ExportAction::COPY_IMAGE
            | ExportAction::COPY_PATH
            | ExportAction::USER_ACTION;
        assert_eq!(
            adjust_actions_for_ocr_export(actions, true),
            ExportAction::SAVE_AS | ExportAction::USER_ACTION
        );
        assert_eq!(
            adjust_actions_for_ocr_export(ExportAction::SAVE | ExportAction::COPY_PATH, true),
            ExportAction::NONE
        );
    }
}
