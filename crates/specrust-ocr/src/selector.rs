//! Pure state for the OCR language selector in Preferences
//! (`OcrLanguageSelector` / `OcrLanguageSelector.cpp`): checkbox list built
//! from available languages (without `osd`), 1–4 limits, default restoration
//! (English preferred, else first), processing lock, modified/default state
//! and explicit save/update semantics.

use std::collections::BTreeMap;

use crate::language::{MAX_OCR_LANGUAGES, OSD_LANGUAGE};

/// Preferred default language code when available.
pub const DEFAULT_OCR_LANGUAGE: &str = "eng";

/// One checkbox row exposed to the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageItem {
    pub code: String,
    pub name: String,
    pub checked: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    code: String,
    name: String,
    checked: bool,
}

/// Pure selector state. `saved` mirrors `Settings::ocrLanguages()` (the
/// persisted configuration), while `entries[].checked` is the temporary
/// selection edited in the Preferences dialog until `save_settings`.
#[derive(Clone, Debug, Default)]
pub struct LanguageSelector {
    entries: Vec<Entry>,
    saved: Vec<String>,
    processing: bool,
}

impl LanguageSelector {
    /// Builds the selector from the available language map (sorted by code as
    /// in `QMap`), the saved configuration and the current OCR status.
    pub fn new(
        available: &BTreeMap<String, String>,
        saved_languages: &[String],
        processing: bool,
    ) -> Self {
        let entries: Vec<Entry> = available
            .iter()
            .filter(|(code, _)| code.as_str() != OSD_LANGUAGE)
            .map(|(code, name)| Entry {
                code: code.clone(),
                name: if name.is_empty() {
                    code.clone()
                } else {
                    name.clone()
                },
                checked: saved_languages.contains(code),
            })
            .collect();
        let mut selector = Self {
            entries,
            saved: saved_languages.to_vec(),
            processing,
        };
        selector.enforce_selection_limits();
        if saved_languages.is_empty() && !selector.entries.is_empty() {
            selector.apply_defaults_unchecked();
        }
        selector
    }

    /// Rebuilds the selector from fresh state (upstream `refresh()`).
    pub fn refresh(
        &mut self,
        available: &BTreeMap<String, String>,
        saved_languages: &[String],
        processing: bool,
    ) {
        *self = Self::new(available, saved_languages, processing);
    }

    pub fn is_processing(&self) -> bool {
        self.processing
    }

    /// Updates the processing flag (`statusChanged`). When leaving processing
    /// the caller is expected to `refresh` from saved settings/availability,
    /// mirroring `OcrLanguageSelector::onOcrManagerStatusChanged`.
    pub fn set_processing(&mut self, processing: bool) -> bool {
        if self.processing == processing {
            return false;
        }
        self.processing = processing;
        true
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn saved_languages(&self) -> &[String] {
        &self.saved
    }

    fn default_code(&self) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.code == DEFAULT_OCR_LANGUAGE)
            .or_else(|| self.entries.first())
            .map(|entry| entry.code.as_str())
    }

    fn selected_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.checked).count()
    }

    pub fn selected_languages(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| entry.checked)
            .map(|entry| entry.code.clone())
            .collect()
    }

    /// Snapshot of rows for QML/C++: order is the available-language order.
    pub fn items(&self) -> Vec<LanguageItem> {
        let selected = self.selected_count();
        let enable_unchecked = !self.processing && selected < MAX_OCR_LANGUAGES;
        self.entries
            .iter()
            .map(|entry| LanguageItem {
                code: entry.code.clone(),
                name: entry.name.clone(),
                checked: entry.checked,
                enabled: !self.processing && (entry.checked || enable_unchecked),
            })
            .collect()
    }

    pub fn is_checked(&self, code: &str) -> bool {
        self.entries
            .iter()
            .find(|entry| entry.code == code)
            .map(|entry| entry.checked)
            .unwrap_or(false)
    }

    pub fn is_enabled(&self, code: &str) -> bool {
        self.items()
            .into_iter()
            .find(|item| item.code == code)
            .map(|item| item.enabled)
            .unwrap_or(false)
    }

    /// Programmatic selection (`setSelectedLanguages`): checks the listed
    /// languages, then enforces limits/defaults.
    pub fn set_selected_languages(&mut self, languages: &[String]) {
        for entry in &mut self.entries {
            entry.checked = languages.contains(&entry.code);
        }
        self.enforce_selection_limits();
    }

    /// Applies the default selection (`eng` if present, otherwise the first
    /// available language). Ignored while processing.
    pub fn apply_defaults(&mut self) -> bool {
        if self.processing {
            return false;
        }
        self.apply_defaults_unchecked()
    }

    fn apply_defaults_unchecked(&mut self) -> bool {
        let Some(default_code) = self.default_code().map(str::to_owned) else {
            return false;
        };
        let mut changed = false;
        for entry in &mut self.entries {
            let checked = entry.code == default_code;
            if entry.checked != checked {
                entry.checked = checked;
                changed = true;
            }
        }
        changed
    }

    /// Handles a checkbox toggle. While processing the toggle is discarded.
    /// Returns `true` when the state accepted the interaction (the UI should
    /// refresh from the authoritative state afterwards).
    pub fn toggle(&mut self, code: &str, checked: bool) -> bool {
        if self.processing {
            return false;
        }
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.code == code) else {
            return false;
        };
        entry.checked = checked;
        self.enforce_selection_limits();
        true
    }

    fn enforce_selection_limits(&mut self) {
        let mut selected = self.selected_count();
        if selected > MAX_OCR_LANGUAGES {
            for entry in self.entries.iter_mut().rev() {
                if entry.checked {
                    entry.checked = false;
                    selected -= 1;
                    break;
                }
            }
        }
        if selected == 0 && !self.entries.is_empty() && !self.processing {
            self.apply_defaults_unchecked();
        }
    }

    /// `hasChanges`: current selection differs from persisted settings.
    pub fn has_changes(&self) -> bool {
        self.selected_languages() != self.saved
    }

    /// `isDefault`: exactly one selected language and it is the default
    /// (`eng` preferred, else first available).
    pub fn is_default(&self) -> bool {
        let selected = self.selected_languages();
        selected.len() == 1 && self.default_code() == Some(selected[0].as_str())
    }

    /// Persists the current selection (`saveSettings`). Returns `Some(new)`
    /// only when the selection actually changed and recognition is not
    /// processing.
    pub fn save_settings(&mut self) -> Option<Vec<String>> {
        if self.processing {
            return None;
        }
        let selected = self.selected_languages();
        if selected == self.saved {
            return None;
        }
        self.saved = selected.clone();
        Some(selected)
    }

    /// Reloads the widget from persisted settings (`updateWidgets`).
    pub fn update_widgets(&mut self, saved_languages: &[String]) {
        self.saved = saved_languages.to_vec();
        self.set_selected_languages(saved_languages);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn languages(codes: &[(&str, &str)]) -> BTreeMap<String, String> {
        codes
            .iter()
            .map(|(code, name)| (code.to_string(), name.to_string()))
            .collect()
    }

    fn three() -> BTreeMap<String, String> {
        languages(&[
            ("afr", "Afrikaans"),
            ("eng", "English"),
            ("spa", "Español"),
            ("osd", "Orientation and Script Detection"),
        ])
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn items_sorted_exclude_osd_and_copy_names() {
        let selector = LanguageSelector::new(&three(), &strings(&["eng"]), false);
        let items = selector.items();
        assert_eq!(items.len(), 3);
        let codes: Vec<&str> = items.iter().map(|item| item.code.as_str()).collect();
        assert_eq!(codes, vec!["afr", "eng", "spa"]);
        let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, vec!["Afrikaans", "English", "Español"]);
        assert!(selector.is_checked("eng"));
        assert!(!selector.is_checked("afr"));
        assert_eq!(selector.selected_languages(), strings(&["eng"]));
    }

    #[test]
    fn missing_display_name_falls_back_to_code() {
        let map = languages(&[("afr", "")]);
        let selector = LanguageSelector::new(&map, &strings(&["afr"]), false);
        assert_eq!(selector.items()[0].name, "afr");
    }

    #[test]
    fn initial_selection_uses_saved_and_ignores_unavailable() {
        let selector = LanguageSelector::new(&three(), &strings(&["spa", "xxx", "afr"]), false);
        assert_eq!(selector.selected_languages(), strings(&["afr", "spa"]));
        assert!(selector.has_changes()); // xxx/order changed vs saved
    }

    #[test]
    fn invalid_saved_falls_back_to_english_when_available() {
        let selector = LanguageSelector::new(&three(), &strings(&["xxx"]), false);
        assert_eq!(selector.selected_languages(), strings(&["eng"]));
        assert!(selector.has_changes());
    }

    #[test]
    fn default_falls_back_to_first_when_english_missing() {
        let map = languages(&[("afr", "Afrikaans"), ("spa", "Español")]);
        let selector = LanguageSelector::new(&map, &[], false);
        assert_eq!(selector.selected_languages(), strings(&["afr"]));
        assert!(selector.is_default());
    }

    #[test]
    fn empty_config_with_english_available_selects_english_default() {
        let selector = LanguageSelector::new(&three(), &[], false);
        assert_eq!(selector.selected_languages(), strings(&["eng"]));
        assert!(selector.is_default());
    }

    #[test]
    fn four_selected_disables_unchecked_keeps_checked_enabled() {
        let map = languages(&[
            ("afr", "Afrikaans"),
            ("deu", "Deutsch"),
            ("eng", "English"),
            ("fra", "Français"),
            ("spa", "Español"),
        ]);
        let selector = LanguageSelector::new(&map, &strings(&["afr", "deu", "eng", "fra"]), false);
        let items = selector.items();
        assert_eq!(items.len(), 5);
        for item in &items {
            if item.checked {
                assert!(item.enabled, "{} checked should stay enabled", item.code);
            } else {
                assert_eq!(item.code, "spa");
                assert!(!item.enabled, "unchecked must be disabled at 4");
            }
        }
    }

    #[test]
    fn five_selected_enforces_limit_by_unchecking_last_checked() {
        let map = languages(&[
            ("afr", "Afrikaans"),
            ("deu", "Deutsch"),
            ("eng", "English"),
            ("fra", "Français"),
            ("spa", "Español"),
        ]);
        let mut selector = LanguageSelector::new(&map, &[], false);
        selector.set_selected_languages(&strings(&["afr", "deu", "eng", "fra", "spa"]));
        assert_eq!(
            selector.selected_languages(),
            strings(&["afr", "deu", "eng", "fra"])
        );
    }

    #[test]
    fn toggling_a_fifth_unchecks_last_exceeded() {
        let map = languages(&[
            ("afr", "Afrikaans"),
            ("deu", "Deutsch"),
            ("eng", "English"),
            ("fra", "Français"),
            ("spa", "Español"),
        ]);
        let mut selector = LanguageSelector::new(&map, &strings(&["deu", "eng", "fra"]), false);
        assert!(selector.toggle("spa", true));
        // Count is 4 now, so unchecked afr becomes disabled in the UI.
        assert!(!selector.is_enabled("afr"));
        // A fifth toggle (e.g. stale UI/programmatic) unchecks the last
        // checked entry in list order (spa), keeping 4 selected.
        assert!(selector.toggle("afr", true));
        assert_eq!(
            selector.selected_languages(),
            strings(&["afr", "deu", "eng", "fra"])
        );
        assert!(selector.is_enabled("afr"));
        assert!(!selector.is_enabled("spa"));
    }

    #[test]
    fn unchecking_last_restores_english_default() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["spa"]), false);
        assert!(selector.toggle("spa", false));
        assert_eq!(selector.selected_languages(), strings(&["eng"]));
        assert!(selector.is_checked("eng"));
    }

    #[test]
    fn unchecking_last_without_english_restores_first_available() {
        let map = languages(&[("afr", "Afrikaans"), ("spa", "Español")]);
        let mut selector = LanguageSelector::new(&map, &strings(&["spa"]), false);
        assert!(selector.toggle("spa", false));
        assert_eq!(selector.selected_languages(), strings(&["afr"]));
    }

    #[test]
    fn apply_defaults_selects_only_default_and_is_blocked_while_processing() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["afr", "spa"]), false);
        assert!(selector.apply_defaults());
        assert_eq!(selector.selected_languages(), strings(&["eng"]));
        assert!(selector.is_default());
        // Already default: no change reported.
        assert!(!selector.apply_defaults());

        let mut processing = LanguageSelector::new(&three(), &strings(&["afr", "spa"]), true);
        assert!(!processing.apply_defaults());
        assert_eq!(processing.selected_languages(), strings(&["afr", "spa"]));
    }

    #[test]
    fn processing_disables_every_item_and_discards_toggles_and_save() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["eng"]), true);
        assert!(selector.items().iter().all(|item| !item.enabled));
        assert!(!selector.toggle("spa", true));
        assert!(!selector.is_checked("spa"));
        assert_eq!(selector.save_settings(), None);
        assert!(!selector.has_changes());
    }

    #[test]
    fn toggles_emit_changes_and_save_persists_only_when_different() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["eng"]), false);
        assert!(!selector.has_changes());
        assert!(selector.is_default());
        assert!(selector.toggle("spa", true));
        assert!(selector.has_changes());
        assert!(!selector.is_default());
        assert_eq!(selector.save_settings(), Some(strings(&["eng", "spa"])));
        assert_eq!(selector.saved_languages(), strings(&["eng", "spa"]));
        assert!(!selector.has_changes());
        assert_eq!(selector.save_settings(), None);
    }

    #[test]
    fn update_widgets_discards_unsaved_changes() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["eng"]), false);
        selector.toggle("spa", true);
        selector.toggle("afr", true);
        assert!(selector.has_changes());
        selector.update_widgets(&strings(&["eng"]));
        assert_eq!(selector.selected_languages(), strings(&["eng"]));
        assert!(!selector.has_changes());
        assert!(selector.is_default());
    }

    #[test]
    fn refresh_rebuilds_from_available_and_saved() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["eng"]), false);
        selector.toggle("spa", true);
        let available = languages(&[("afr", "Afrikaans"), ("eng", "English")]);
        selector.refresh(&available, &strings(&["afr", "eng"]), true);
        assert_eq!(selector.items().len(), 2);
        assert_eq!(selector.selected_languages(), strings(&["afr", "eng"]));
        assert!(selector.is_processing());
        assert!(selector.items().iter().all(|item| !item.enabled));
        assert!(!selector.has_changes());
    }

    #[test]
    fn empty_available_has_no_items_and_no_default() {
        let selector = LanguageSelector::new(&BTreeMap::new(), &strings(&["eng"]), false);
        assert!(selector.is_empty());
        assert!(selector.items().is_empty());
        assert!(selector.selected_languages().is_empty());
        assert!(!selector.is_default());
        let mut selector = selector;
        assert_eq!(selector.save_settings(), Some(vec![]));
    }

    #[test]
    fn set_processing_transition_reports_change() {
        let mut selector = LanguageSelector::new(&three(), &strings(&["eng"]), false);
        assert!(selector.set_processing(true));
        assert!(!selector.set_processing(true));
        assert!(selector.is_processing());
        assert!(selector.set_processing(false));
        assert!(!selector.is_processing());
        assert!(selector.is_enabled("eng"));
        assert!(selector.is_enabled("afr"));
    }
}
