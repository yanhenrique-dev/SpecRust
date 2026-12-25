//! Ports of the five kconf_update scripts shipped by Spectacle 6.8.80
//! (24.02.0 and 24.05.2). They operate on raw KConfigFile values so unknown
//! groups/keys stay untouched.

use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;

use crate::kconfig::{KConfigFile, decode_string, encode_string};
use crate::settings::{DefaultLocations, location_url_with_trailing_slash};

/// Birth-time threshold used by keep_old_save_location / keep_old_filename_templates:
/// 2024-02-28T00:00:00Z.
pub const KEEP_OLD_THRESHOLD_UNIX: u64 = 1_709_078_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationId {
    VideoFormat,
    KeepOldSaveLocation,
    RenameSettings,
    KeepOldFilenameTemplates,
    ChangePlaceholderFormat,
}

impl MigrationId {
    pub const fn kconf_update_id(self) -> &'static str {
        match self {
            Self::VideoFormat => "24.02.0-video_format",
            Self::KeepOldSaveLocation => "24.02.0-keep_old_save_location",
            Self::RenameSettings => "24.02.0-rename_settings",
            Self::KeepOldFilenameTemplates => "24.02.0-keep_old_filename_templates",
            Self::ChangePlaceholderFormat => "24.05.2-change_placeholder_format",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MigrationContext<'a> {
    pub locations: &'a DefaultLocations,
    /// File creation ("birth") time, matching QFileInfo::birthTime().
    pub file_created: Option<SystemTime>,
}

impl MigrationContext<'_> {
    fn file_is_old_enough(&self) -> bool {
        let Some(created) = self.file_created else {
            return false;
        };
        let threshold = UNIX_EPOCH + std::time::Duration::from_secs(KEEP_OLD_THRESHOLD_UNIX);
        created <= threshold
    }
}

/// Run all five migrations in the same order as kconf_update/spectacle.upd.
/// Returns the migrations that changed the file. The migrations are idempotent.
pub fn run_all(file: &mut KConfigFile, ctx: &MigrationContext<'_>) -> Vec<MigrationId> {
    let mut applied = Vec::new();
    if migrate_video_format(file) {
        applied.push(MigrationId::VideoFormat);
    }
    if migrate_keep_old_save_location(file, ctx) {
        applied.push(MigrationId::KeepOldSaveLocation);
    }
    if migrate_rename_settings(file) {
        applied.push(MigrationId::RenameSettings);
    }
    if migrate_keep_old_filename_templates(file, ctx) {
        applied.push(MigrationId::KeepOldFilenameTemplates);
    }
    if migrate_change_placeholder_format(file) {
        applied.push(MigrationId::ChangePlaceholderFormat);
    }
    applied
}

/// 24.02.0-video_format: delete old video settings, move the old Save group to
/// ImageSave and rename its entries.
pub fn migrate_video_format(file: &mut KConfigFile) -> bool {
    let mut changed = false;

    changed |= file.remove("GuiConfig", "videoFormat").is_some();

    if let Some(mut save_entries) = file.remove_group("Save") {
        changed = true; // the Save group itself is removed by the C++ migration
        for old_key in [
            "defaultVideoSaveLocation",
            "defaultSaveVideoFormat",
            "saveVideoFormat",
        ] {
            save_entries.remove(old_key);
        }
        if !save_entries.is_empty() {
            let image = file.group_mut("ImageSave");
            for (key, value) in save_entries {
                image.insert(key, value);
            }
        }
    }

    let renames = [
        ("defaultSaveLocation", "imageSaveLocation"),
        ("compressionQuality", "imageCompressionQuality"),
        ("defaultSaveImageFormat", "preferredImageFormat"),
        ("saveFilenameFormat", "imageFilenameFormat"),
        ("lastSaveLocation", "lastImageSaveLocation"),
        ("lastSaveAsLocation", "lastImageSaveAsLocation"),
    ];
    for (old, new) in renames {
        changed |= file.rename_key("ImageSave", old, new);
    }
    changed
}

/// 24.02.0-keep_old_save_location: for configs created up to 2024-02-28, fill
/// the new image/video save locations with the pre-split defaults (Pictures/
/// and Videos/) when they are missing or empty.
pub fn migrate_keep_old_save_location(file: &mut KConfigFile, ctx: &MigrationContext<'_>) -> bool {
    if !ctx.file_is_old_enough() {
        return false;
    }
    let mut changed = false;
    if is_entry_empty(file, "ImageSave", "imageSaveLocation") {
        let url = location_url_with_trailing_slash(&ctx.locations.pictures_dir);
        file.set_raw("ImageSave", "imageSaveLocation", encode_string(&url));
        changed = true;
    }
    if is_entry_empty(file, "VideoSave", "videoSaveLocation") {
        let url = location_url_with_trailing_slash(&ctx.locations.videos_dir);
        file.set_raw("VideoSave", "videoSaveLocation", encode_string(&url));
        changed = true;
    }
    changed
}

/// 24.02.0-rename_settings: rename legacy keys and fix two legacy enum values.
pub fn migrate_rename_settings(file: &mut KConfigFile) -> bool {
    let mut changed = false;

    let renames: &[(&str, &[(&str, &str)])] = &[
        (
            "General",
            &[
                ("onLaunchAction", "launchAction"),
                ("printKeyActionRunning", "printKeyRunningAction"),
                ("rememberLastRectangularRegion", "rememberSelectionRect"),
            ],
        ),
        (
            "GuiConfig",
            &[
                ("cropRegion", "selectionRect"),
                ("onClickChecked", "captureOnClick"),
                ("useLightMaskColour", "useLightMaskColor"),
            ],
        ),
        (
            "ImageSave",
            &[("imageFilenameFormat", "imageFilenameTemplate")],
        ),
        (
            "VideoSave",
            &[("videoFilenameFormat", "videoFilenameTemplate")],
        ),
    ];
    for (group, pairs) in renames {
        for (old, new) in *pairs {
            changed |= file.rename_key(group, old, new);
        }
    }

    // replaceEntryValues: compare decoded value, write canonical value.
    changed |= replace_entry_value(
        file,
        "General",
        "launchAction",
        "UseLastUsedCapturemode",
        "UseLastUsedCaptureMode",
    );
    changed |= replace_entry_value(
        file,
        "General",
        "rememberSelectionRect",
        "UntilSpectacleIsClosed",
        "UntilClosed",
    );
    changed
}

/// 24.02.0-keep_old_filename_templates: for old configs, preserve the pre-24.02
/// plain templates when the current template entry is missing or empty.
pub fn migrate_keep_old_filename_templates(
    file: &mut KConfigFile,
    ctx: &MigrationContext<'_>,
) -> bool {
    if !ctx.file_is_old_enough() {
        return false;
    }
    let mut changed = false;
    if is_entry_empty(file, "ImageSave", "imageFilenameTemplate") {
        file.set_raw(
            "ImageSave",
            "imageFilenameTemplate",
            encode_string("Screenshot_<yyyy><MM><dd>_<HH><mm><ss>"),
        );
        changed = true;
    }
    if is_entry_empty(file, "VideoSave", "videoFilenameTemplate") {
        file.set_raw(
            "VideoSave",
            "videoFilenameTemplate",
            encode_string("Screencast_<yyyy><MM><dd>_<HH><mm><ss>"),
        );
        changed = true;
    }
    changed
}

/// 24.05.2-change_placeholder_format: convert legacy %-tokens to <token> and
/// %Nd sequential numbering to <###>.
pub fn migrate_change_placeholder_format(file: &mut KConfigFile) -> bool {
    let mut changed = false;
    // QMap key order (lexicographic by old token).
    let token_map = [
        ("%D", "<dd>"),
        ("%H", "<HH>"),
        ("%M", "<MM>"),
        ("%N", "<MMMM>"),
        ("%S", "<ss>"),
        ("%T", "<title>"),
        ("%Y", "<yyyy>"),
        ("%m", "<mm>"),
        ("%n", "<MMM>"),
        ("%t", "<t>"),
        ("%y", "<yy>"),
    ];

    let sequence_re = Regex::new(r"%(\d*)d").expect("regex de sequencia valido");
    for (group, key) in [
        ("ImageSave", "imageFilenameTemplate"),
        ("VideoSave", "videoFilenameTemplate"),
    ] {
        if is_entry_empty(file, group, key) {
            continue;
        }
        let Some(raw) = file.get_raw(group, key) else {
            continue;
        };
        let mut value = decode_string(raw);
        let original = value.clone();

        for (old_token, new_token) in token_map {
            if value.contains(old_token) && !value.contains(new_token) {
                value = value.replace(old_token, new_token);
            }
        }

        value = sequence_re
            .replace_all(&value, |caps: &regex::Captures<'_>| {
                let padding = caps
                    .get(1)
                    .map(|m| m.as_str())
                    .filter(|s| !s.is_empty())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0)
                    .max(1);
                format!("<{}>", "#".repeat(padding))
            })
            .into_owned();

        if value != original {
            file.set_raw(group, key, encode_string(&value));
            changed = true;
        }
    }
    changed
}

fn replace_entry_value(
    file: &mut KConfigFile,
    group: &str,
    key: &str,
    old_value: &str,
    new_value: &str,
) -> bool {
    let Some(raw) = file.get_raw(group, key) else {
        return false;
    };
    if decode_string(raw) != old_value {
        return false;
    }
    file.set_raw(group, key, encode_string(new_value));
    true
}

/// isEntryDefault: group/key missing or decoded value empty.
fn is_entry_empty(file: &KConfigFile, group: &str, key: &str) -> bool {
    match file.get_raw(group, key) {
        None => true,
        Some(raw) => decode_string(raw).is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn locs() -> DefaultLocations {
        DefaultLocations::new("/home/user/Pictures", "/home/user/Videos")
    }

    fn old_ctx(locations: &DefaultLocations) -> MigrationContext<'_> {
        MigrationContext {
            locations,
            file_created: Some(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
        }
    }

    fn new_ctx(locations: &DefaultLocations) -> MigrationContext<'_> {
        MigrationContext {
            locations,
            file_created: Some(UNIX_EPOCH + Duration::from_secs(KEEP_OLD_THRESHOLD_UNIX + 1)),
        }
    }

    #[test]
    fn video_format_migration_moves_save_group_and_deletes_old_video_keys() {
        let mut file = KConfigFile::parse(
            "[GuiConfig]\nvideoFormat=1\nkeep=yes\n\n[Save]\ndefaultSaveLocation=file:///tmp/old/\ncompressionQuality=85\ndefaultSaveImageFormat=webp\nsaveFilenameFormat=Foto_<yyyy>\nlastSaveLocation=file:///tmp/old/a.png\nlastSaveAsLocation=file:///tmp/old/b.png\ndefaultVideoSaveLocation=file:///tmp/v/\ndefaultSaveVideoFormat=1\nsaveVideoFormat=1\n\n[ImageSave]\nexisting=1\n",
        );
        assert!(migrate_video_format(&mut file));
        assert_eq!(file.get_raw("GuiConfig", "videoFormat"), None);
        assert_eq!(file.get_raw("GuiConfig", "keep"), Some("yes"));
        assert!(file.group("Save").is_none());
        assert_eq!(
            file.get_raw("ImageSave", "imageSaveLocation"),
            Some("file:///tmp/old/")
        );
        assert_eq!(
            file.get_raw("ImageSave", "imageCompressionQuality"),
            Some("85")
        );
        assert_eq!(
            file.get_raw("ImageSave", "preferredImageFormat"),
            Some("webp")
        );
        assert_eq!(
            file.get_raw("ImageSave", "imageFilenameFormat"),
            Some("Foto_<yyyy>")
        );
        assert_eq!(
            file.get_raw("ImageSave", "lastImageSaveLocation"),
            Some("file:///tmp/old/a.png")
        );
        assert_eq!(
            file.get_raw("ImageSave", "lastImageSaveAsLocation"),
            Some("file:///tmp/old/b.png")
        );
        assert_eq!(file.get_raw("ImageSave", "existing"), Some("1"));
        assert_eq!(file.get_raw("ImageSave", "defaultVideoSaveLocation"), None);
        assert!(!migrate_video_format(&mut file));
    }

    #[test]
    fn rename_settings_migration_matches_kconf_update() {
        let mut file = KConfigFile::parse(
            "[General]\nonLaunchAction=UseLastUsedCapturemode\nprintKeyActionRunning=FocusWindow\nrememberLastRectangularRegion=UntilSpectacleIsClosed\n\n[GuiConfig]\ncropRegion=1,2,3,4\nonClickChecked=true\nuseLightMaskColour=true\n\n[ImageSave]\nimageFilenameFormat=Old_<yyyy>\n\n[VideoSave]\nvideoFilenameFormat=OldV_<yyyy>\n",
        );
        assert!(migrate_rename_settings(&mut file));
        assert_eq!(
            file.get_raw("General", "launchAction"),
            Some("UseLastUsedCaptureMode")
        );
        assert_eq!(
            file.get_raw("General", "printKeyRunningAction"),
            Some("FocusWindow")
        );
        assert_eq!(
            file.get_raw("General", "rememberSelectionRect"),
            Some("UntilClosed")
        );
        assert_eq!(file.get_raw("General", "onLaunchAction"), None);
        assert_eq!(file.get_raw("General", "printKeyActionRunning"), None);
        assert_eq!(
            file.get_raw("General", "rememberLastRectangularRegion"),
            None
        );
        assert_eq!(file.get_raw("GuiConfig", "selectionRect"), Some("1,2,3,4"));
        assert_eq!(file.get_raw("GuiConfig", "captureOnClick"), Some("true"));
        assert_eq!(file.get_raw("GuiConfig", "useLightMaskColor"), Some("true"));
        assert_eq!(
            file.get_raw("ImageSave", "imageFilenameTemplate"),
            Some("Old_<yyyy>")
        );
        assert_eq!(
            file.get_raw("VideoSave", "videoFilenameTemplate"),
            Some("OldV_<yyyy>")
        );
        assert!(!migrate_rename_settings(&mut file));
    }

    #[test]
    fn keep_old_save_location_only_for_old_files_and_missing_or_empty_entries() {
        let locs = locs();
        let mut file = KConfigFile::parse("[ImageSave]\nimageSaveLocation=\nkept=1\n");
        assert!(migrate_keep_old_save_location(&mut file, &old_ctx(&locs)));
        assert_eq!(
            file.get_raw("ImageSave", "imageSaveLocation"),
            Some("file:///home/user/Pictures/")
        );
        assert_eq!(
            file.get_raw("VideoSave", "videoSaveLocation"),
            Some("file:///home/user/Videos/")
        );
        assert_eq!(file.get_raw("ImageSave", "kept"), Some("1"));

        // Non-empty existing values are not overwritten.
        let mut file2 = KConfigFile::parse(
            "[ImageSave]\nimageSaveLocation=file:///custom/\n[VideoSave]\nvideoSaveLocation=file:///v/\n",
        );
        assert!(!migrate_keep_old_save_location(&mut file2, &old_ctx(&locs)));

        // New files (created after threshold) are untouched.
        let mut file3 = KConfigFile::parse("");
        assert!(!migrate_keep_old_save_location(&mut file3, &new_ctx(&locs)));
        assert!(file3.group("ImageSave").is_none());

        // Missing creation time is untouched (matches invalid birthTime in C++).
        let mut file4 = KConfigFile::parse("");
        let ctx_none = MigrationContext {
            locations: &locs,
            file_created: None,
        };
        assert!(!migrate_keep_old_save_location(&mut file4, &ctx_none));
    }

    #[test]
    fn keep_old_filename_templates_only_for_old_files_and_empty_entries() {
        let locs = locs();
        let mut file = KConfigFile::parse("[ImageSave]\nimageFilenameTemplate=\n");
        assert!(migrate_keep_old_filename_templates(
            &mut file,
            &old_ctx(&locs)
        ));
        assert_eq!(
            file.get_raw("ImageSave", "imageFilenameTemplate"),
            Some("Screenshot_<yyyy><MM><dd>_<HH><mm><ss>")
        );
        assert_eq!(
            file.get_raw("VideoSave", "videoFilenameTemplate"),
            Some("Screencast_<yyyy><MM><dd>_<HH><mm><ss>")
        );
        assert!(!migrate_keep_old_filename_templates(
            &mut file,
            &old_ctx(&locs)
        ));

        let mut custom = KConfigFile::parse(
            "[ImageSave]\nimageFilenameTemplate=Custom\n[VideoSave]\nvideoFilenameTemplate=CustomV\n",
        );
        assert!(!migrate_keep_old_filename_templates(
            &mut custom,
            &old_ctx(&locs)
        ));
        assert_eq!(
            custom.get_raw("ImageSave", "imageFilenameTemplate"),
            Some("Custom")
        );

        let mut untouched = KConfigFile::parse("");
        assert!(!migrate_keep_old_filename_templates(
            &mut untouched,
            &new_ctx(&locs)
        ));
        assert!(untouched.group("ImageSave").is_none());
    }

    #[test]
    fn change_placeholder_format_converts_tokens_and_sequence_padding() {
        let mut file = KConfigFile::parse(
            "[ImageSave]\nimageFilenameTemplate=Foto_%Y-%m-%d_%H%M%S_%T_%03d\n\n[VideoSave]\nvideoFilenameTemplate=Video_%y%n%N_%2d\n",
        );
        assert!(migrate_change_placeholder_format(&mut file));
        assert_eq!(
            file.get_raw("ImageSave", "imageFilenameTemplate"),
            Some("Foto_<yyyy>-<mm>-<#>_<HH><MM><ss>_<title>_<###>")
        );
        assert_eq!(
            file.get_raw("VideoSave", "videoFilenameTemplate"),
            Some("Video_<yy><MMM><MMMM>_<##>")
        );
        assert!(!migrate_change_placeholder_format(&mut file));

        // Already-new template is left untouched.
        let mut migrated = KConfigFile::parse(
            "[ImageSave]\nimageFilenameTemplate=Screenshot_<yyyy><MM><dd>_<HH><mm><ss>\n",
        );
        assert!(!migrate_change_placeholder_format(&mut migrated));
        // Legacy %Y is kept when the new token is already present (C++ condition).
        let mut mixed = KConfigFile::parse("[ImageSave]\nimageFilenameTemplate=%Y_<yyyy>\n");
        assert!(!migrate_change_placeholder_format(&mut mixed));
        assert_eq!(
            mixed.get_raw("ImageSave", "imageFilenameTemplate"),
            Some("%Y_<yyyy>")
        );
        // Empty/default entry is skipped.
        let mut empty = KConfigFile::parse("[ImageSave]\nimageFilenameTemplate=\n");
        assert!(!migrate_change_placeholder_format(&mut empty));
    }

    #[test]
    fn run_all_order_and_idempotence() {
        let locs = locs();
        let mut file = KConfigFile::parse(
            "[General]\nonLaunchAction=UseLastUsedCapturemode\nrememberLastRectangularRegion=UntilSpectacleIsClosed\n\n[GuiConfig]\nvideoFormat=1\n\n[Save]\ndefaultSaveLocation=file:///old/\ncompressionQuality=70\ndefaultSaveImageFormat=png\nsaveFilenameFormat=Foto_%Y%m%d_%03d\nlastSaveLocation=file:///old/a.png\nlastSaveAsLocation=file:///old/b.png\n",
        );
        let ctx = old_ctx(&locs);
        let applied = run_all(&mut file, &ctx);
        assert_eq!(
            applied,
            vec![
                MigrationId::VideoFormat,
                MigrationId::KeepOldSaveLocation,
                MigrationId::RenameSettings,
                MigrationId::KeepOldFilenameTemplates,
                MigrationId::ChangePlaceholderFormat,
            ]
        );
        assert_eq!(
            file.get_raw("ImageSave", "imageSaveLocation"),
            Some("file:///old/")
        );
        assert_eq!(
            file.get_raw("ImageSave", "imageFilenameTemplate"),
            Some("Foto_<yyyy><mm><#>_<###>")
        );
        assert_eq!(
            file.get_raw("General", "launchAction"),
            Some("UseLastUsedCaptureMode")
        );
        assert_eq!(
            file.get_raw("General", "rememberSelectionRect"),
            Some("UntilClosed")
        );
        // Video location/template were absent in the old file -> filled by keep_old migrations.
        assert_eq!(
            file.get_raw("VideoSave", "videoSaveLocation"),
            Some("file:///home/user/Videos/")
        );
        assert_eq!(
            file.get_raw("VideoSave", "videoFilenameTemplate"),
            Some("Screencast_<yyyy><MM><dd>_<HH><mm><ss>")
        );

        let second = run_all(&mut file, &ctx);
        assert!(
            second.is_empty(),
            "migrações devem ser idempotentes: {second:?}"
        );
    }

    #[test]
    fn new_or_missing_birth_time_skips_keep_old_migrations() {
        let locs = locs();
        let mut file = KConfigFile::parse("[General]\nonLaunchAction=UseLastUsedCapturemode\n");
        let ctx = new_ctx(&locs);
        let applied = run_all(&mut file, &ctx);
        assert_eq!(applied, vec![MigrationId::RenameSettings]);
        assert_eq!(
            file.get_raw("General", "launchAction"),
            Some("UseLastUsedCaptureMode")
        );
        assert!(file.group("ImageSave").is_none());
        assert!(file.group("VideoSave").is_none());
    }

    #[test]
    fn migration_ids_match_spectacle_upd() {
        let ids: Vec<&str> = [
            MigrationId::VideoFormat,
            MigrationId::KeepOldSaveLocation,
            MigrationId::RenameSettings,
            MigrationId::KeepOldFilenameTemplates,
            MigrationId::ChangePlaceholderFormat,
        ]
        .iter()
        .map(|m| m.kconf_update_id())
        .collect();
        assert_eq!(
            ids,
            vec![
                "24.02.0-video_format",
                "24.02.0-keep_old_save_location",
                "24.02.0-rename_settings",
                "24.02.0-keep_old_filename_templates",
                "24.05.2-change_placeholder_format",
            ]
        );
    }
}
