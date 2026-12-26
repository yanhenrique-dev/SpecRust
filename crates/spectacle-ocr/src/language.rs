//! Tesseract language codes, localized display names, `*.traineddata`
//! discovery and the initialization/validation/fallback rules ported from
//! `OcrManager.cpp` / `OcrWorker`.

use std::collections::BTreeSet;
use std::path::Path;

/// `OcrManager::MAX_OCR_LANGUAGES`.
pub const MAX_OCR_LANGUAGES: usize = 4;
/// `OcrManager::MIN_OCR_LANGUAGES`.
pub const MIN_OCR_LANGUAGES: usize = 1;
/// Orientation and Script Detection pseudo-language; never passed to Tesseract.
pub const OSD_LANGUAGE: &str = "osd";
/// Math/equation pseudo-language.
pub const EQU_LANGUAGE: &str = "equ";

/// Complete `tesseractToIsoMap` from `OcrManager::tesseractLangName`.
const TESSERACT_TO_ISO: &[(&str, &str)] = &[
    ("afr", "af"),
    ("ara", "ar"),
    ("aze", "az"),
    ("aze_cyrl", "az"),
    ("bel", "be"),
    ("ben", "bn"),
    ("bul", "bg"),
    ("cat", "ca"),
    ("ces", "cs"),
    ("chi_sim", "zh_CN"),
    ("chi_tra", "zh_TW"),
    ("cym", "cy"),
    ("dan", "da"),
    ("dan_frak", "da"),
    ("deu", "de"),
    ("deu_frak", "de"),
    ("deu_latf", "de"),
    ("ell", "el"),
    ("eng", "en"),
    ("epo", "eo"),
    ("est", "et"),
    ("eus", "eu"),
    ("fas", "fa"),
    ("fin", "fi"),
    ("fra", "fr"),
    ("frk", "de"),
    ("gla", "gd"),
    ("gle", "ga"),
    ("glg", "gl"),
    ("heb", "he"),
    ("hin", "hi"),
    ("hrv", "hr"),
    ("hun", "hu"),
    ("ind", "id"),
    ("isl", "is"),
    ("ita", "it"),
    ("ita_old", "it"),
    ("jpn", "ja"),
    ("kor", "ko"),
    ("kor_vert", "ko"),
    ("lav", "lv"),
    ("lit", "lt"),
    ("nld", "nl"),
    ("nor", "no"),
    ("pol", "pl"),
    ("por", "pt"),
    ("ron", "ro"),
    ("rus", "ru"),
    ("slk", "sk"),
    ("slk_frak", "sk"),
    ("slv", "sl"),
    ("spa", "es"),
    ("spa_old", "es"),
    ("srp", "sr"),
    ("srp_latn", "sr"),
    ("swe", "sv"),
    ("tur", "tr"),
    ("ukr", "uk"),
    ("vie", "vi"),
    ("amh", "am"),
    ("asm", "as"),
    ("bod", "bo"),
    ("dzo", "dz"),
    ("guj", "gu"),
    ("kan", "kn"),
    ("kat", "ka"),
    ("kat_old", "ka"),
    ("kaz", "kk"),
    ("khm", "km"),
    ("kir", "ky"),
    ("lao", "lo"),
    ("mal", "ml"),
    ("mar", "mr"),
    ("mya", "my"),
    ("nep", "ne"),
    ("ori", "or"),
    ("pan", "pa"),
    ("sin", "si"),
    ("tam", "ta"),
    ("tel", "te"),
    ("tha", "th"),
    ("urd", "ur"),
    ("bos", "bs"),
    ("bre", "br"),
    ("cos", "co"),
    ("fao", "fo"),
    ("fil", "tl"),
    ("fry", "fy"),
    ("hat", "ht"),
    ("hye", "hy"),
    ("iku", "iu"),
    ("jav", "jv"),
    ("kmr", "ku"),
    ("kur", "ku"),
    ("lat", "la"),
    ("ltz", "lb"),
    ("mkd", "mk"),
    ("mlt", "mt"),
    ("mon", "mn"),
    ("mri", "mi"),
    ("msa", "ms"),
    ("oci", "oc"),
    ("pus", "ps"),
    ("que", "qu"),
    ("san", "sa"),
    ("snd", "sd"),
    ("sqi", "sq"),
    ("sun", "su"),
    ("swa", "sw"),
    ("tat", "tt"),
    ("tgk", "tg"),
    ("tgl", "tl"),
    ("tir", "ti"),
    ("ton", "to"),
    ("uig", "ug"),
    ("uzb", "uz"),
    ("uzb_cyrl", "uz"),
    ("yid", "yi"),
    ("yor", "yo"),
];

/// Returns the ISO 639 code mapped from a Tesseract language code.
pub fn iso_code_for_tesseract(code: &str) -> Option<&'static str> {
    TESSERACT_TO_ISO
        .iter()
        .find(|(tesseract, _)| *tesseract == code)
        .map(|(_, iso)| *iso)
}

/// Names of the two pseudo-languages with hardcoded (already translated) labels.
pub fn special_language_name(code: &str) -> Option<&'static str> {
    match code {
        "equ" => Some("Math/Equation Detection"),
        "osd" => Some("Orientation and Script Detection"),
        _ => None,
    }
}

fn uppercase_first(value: String) -> String {
    let mut chars = value.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// Port of `OcrManager::tesseractLangName`: returns the localized language
/// name from QLocale when available, otherwise the Tesseract code itself.
///
/// `native_name` and `language_name` receive the ISO code and mirror
/// `QLocale(iso).nativeLanguageName()` / `QLocale::languageToString(...)`.
pub fn language_display_name<F, G>(code: &str, native_name: F, language_name: G) -> String
where
    F: Fn(&str) -> Option<String>,
    G: Fn(&str) -> Option<String>,
{
    if let Some(name) = special_language_name(code) {
        return name.to_string();
    }
    if let Some(iso) = iso_code_for_tesseract(code) {
        if let Some(name) = native_name(iso).filter(|name| !name.is_empty()) {
            return uppercase_first(name);
        }
        if let Some(name) = language_name(iso).filter(|name| !name.is_empty()) {
            return uppercase_first(name);
        }
    }
    code.to_string()
}

/// Discovers Tesseract `*.traineddata` files in a tessdata directory.
///
/// The result excludes the reserved `osd` pseudo-language and is sorted and
/// deduplicated, mirroring `setupAvailableLanguages` filtered for real
/// languages (as required by the OCR parity matrix).
pub fn discover_languages(tessdata_dir: &Path) -> Vec<String> {
    let mut found = BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(tessdata_dir) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("traineddata") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if stem.is_empty() || stem == OSD_LANGUAGE || stem == EQU_LANGUAGE {
            continue;
        }
        found.insert(stem.to_string());
    }
    found.into_iter().collect()
}

/// Normalizes an engine-provided available language list: sorted, unique,
/// excluding pseudo-languages that are not real traineddata (`osd`/`equ`).
pub fn normalize_available_languages(languages: &[String]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for language in languages {
        let code = language.trim();
        if code.is_empty() || code == OSD_LANGUAGE || code == EQU_LANGUAGE {
            continue;
        }
        set.insert(code.to_string());
    }
    set.into_iter().collect()
}

/// Port of `OcrWorker::applyLanguages` filtering: skips `osd`, drops
/// languages missing from the available set, removes duplicates preserving
/// order and clamps to [`MAX_OCR_LANGUAGES`].
pub fn validate_languages(requested: &[String], available: &[String]) -> Vec<String> {
    let mut valid = Vec::new();
    for language in requested {
        let code = language.as_str();
        if code == OSD_LANGUAGE || code == EQU_LANGUAGE {
            continue;
        }
        if !available.iter().any(|available| available == code) {
            continue;
        }
        if !valid.iter().any(|existing: &String| existing == code) {
            valid.push(code.to_string());
        }
    }
    valid.truncate(MAX_OCR_LANGUAGES);
    valid
}

/// Outcome of resolving the initial active language list at engine startup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitialSelection {
    /// Languages to activate on the Tesseract engine.
    pub active: Vec<String>,
    /// True when the resolved list differs from the configured/settings list
    /// (so the caller must persist the corrected configuration).
    pub corrected: bool,
    /// True when no configured language was usable and the first available
    /// non-`osd` language was picked.
    pub fallback_used: bool,
}

/// Port of the language selection in `OcrWorker::init`: keeps valid configured
/// languages, otherwise falls back to the first available non-`osd` language.
/// Returns `None` when no usable language exists at all.
pub fn select_initial_languages(
    configured: &[String],
    available: &[String],
) -> Option<InitialSelection> {
    let normalized = normalize_available_languages(available);
    let mut active = validate_languages(configured, &normalized);
    let mut fallback_used = false;
    if active.is_empty() {
        active.push(normalized.first()?.clone());
        fallback_used = true;
    }
    let corrected = active.as_slice() != configured;
    Some(InitialSelection {
        active,
        corrected,
        fallback_used,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn iso_map_covers_upstream_examples_and_variants() {
        assert_eq!(iso_code_for_tesseract("deu_frak"), Some("de"));
        assert_eq!(iso_code_for_tesseract("deu_latf"), Some("de"));
        assert_eq!(iso_code_for_tesseract("ell"), Some("el"));
        assert_eq!(iso_code_for_tesseract("eng"), Some("en"));
        assert_eq!(iso_code_for_tesseract("epo"), Some("eo"));
        assert_eq!(iso_code_for_tesseract("chi_sim"), Some("zh_CN"));
        assert_eq!(iso_code_for_tesseract("chi_tra"), Some("zh_TW"));
        assert_eq!(iso_code_for_tesseract("srp_latn"), Some("sr"));
        assert_eq!(iso_code_for_tesseract("uzb_cyrl"), Some("uz"));
        assert_eq!(iso_code_for_tesseract("yor"), Some("yo"));
        assert_eq!(iso_code_for_tesseract("unknown"), None);
        assert_eq!(iso_code_for_tesseract("osd"), None);
        assert_eq!(iso_code_for_tesseract("equ"), None);
        assert_eq!(TESSERACT_TO_ISO.len(), 119);
    }

    #[test]
    fn special_pseudo_languages_have_fixed_names() {
        assert_eq!(
            language_display_name("equ", |_| None, |_| None),
            "Math/Equation Detection"
        );
        assert_eq!(
            language_display_name("osd", |_| None, |_| None),
            "Orientation and Script Detection"
        );
    }

    #[test]
    fn display_name_prefers_native_name_and_uppercases_first_letter() {
        let name = language_display_name(
            "deu",
            |iso| (iso == "de").then(|| "deutsch".to_string()),
            |_| Some("German".to_string()),
        );
        assert_eq!(name, "Deutsch");
    }

    #[test]
    fn display_name_falls_back_to_locale_language_name() {
        let name = language_display_name(
            "eng",
            |_| None,
            |iso| (iso == "en").then(|| "english".to_string()),
        );
        assert_eq!(name, "English");
    }

    #[test]
    fn display_name_falls_back_to_tesseract_code() {
        assert_eq!(
            language_display_name("xyz_custom", |_| None, |_| None),
            "xyz_custom"
        );
        assert_eq!(
            language_display_name("eng", |_| Some(String::new()), |_| None),
            "eng"
        );
    }

    #[test]
    fn discover_languages_excludes_osd_sorts_and_ignores_other_files() {
        let dir = std::env::temp_dir().join(format!(
            "spectacle-ocr-langs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spa.traineddata"), b"").unwrap();
        fs::write(dir.join("eng.traineddata"), b"").unwrap();
        fs::write(dir.join("osd.traineddata"), b"").unwrap();
        fs::write(dir.join("equ.traineddata"), b"").unwrap();
        fs::write(dir.join("README"), b"").unwrap();
        fs::create_dir(dir.join("dir.traineddata")).unwrap();
        let languages = discover_languages(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(languages, strings(&["eng", "spa"]));
    }

    #[test]
    fn discover_languages_missing_directory_is_empty() {
        let missing = std::env::temp_dir().join("spectacle-ocr-does-not-exist-xyz");
        assert!(discover_languages(&missing).is_empty());
    }

    #[test]
    fn validate_languages_skips_unavailable_osd_duplicates_and_clamps() {
        let available = strings(&["afr", "deu", "eng", "fra", "por", "spa"]);
        assert_eq!(
            validate_languages(
                &strings(&["osd", "eng", "xxx", "eng", "spa", "fra", "por", "deu"]),
                &available
            ),
            strings(&["eng", "spa", "fra", "por"])
        );
        assert!(validate_languages(&strings(&["osd", "missing"]), &available).is_empty());
        assert!(validate_languages(&[], &available).is_empty());
    }

    #[test]
    fn select_initial_keeps_valid_configured_languages_without_correction() {
        let available = strings(&["afr", "eng", "spa"]);
        let selection = select_initial_languages(&strings(&["eng", "spa"]), &available).unwrap();
        assert_eq!(selection.active, strings(&["eng", "spa"]));
        assert!(!selection.corrected);
        assert!(!selection.fallback_used);
    }

    #[test]
    fn select_initial_marks_correction_when_filtering_configured_list() {
        let available = strings(&["afr", "eng", "spa"]);
        let selection = select_initial_languages(&strings(&["xxx", "eng"]), &available).unwrap();
        assert_eq!(selection.active, strings(&["eng"]));
        assert!(selection.corrected);
        assert!(!selection.fallback_used);
    }

    #[test]
    fn select_initial_falls_back_to_first_available_non_osd() {
        let available = strings(&["osd", "afr", "eng"]);
        let selection = select_initial_languages(&strings(&["xxx"]), &available).unwrap();
        assert_eq!(selection.active, strings(&["afr"]));
        assert!(selection.corrected);
        assert!(selection.fallback_used);
    }

    #[test]
    fn select_initial_empty_configured_uses_fallback_and_marks_corrected() {
        let available = strings(&["afr", "eng"]);
        let selection = select_initial_languages(&[], &available).unwrap();
        assert_eq!(selection.active, strings(&["afr"]));
        assert!(selection.corrected);
        assert!(selection.fallback_used);
    }

    #[test]
    fn select_initial_without_any_real_language_fails() {
        assert!(select_initial_languages(&strings(&["eng"]), &strings(&["osd"])).is_none());
        assert!(select_initial_languages(&strings(&["eng"]), &[]).is_none());
    }

    #[test]
    fn normalize_available_sorts_dedupes_and_drops_pseudo_languages() {
        let normalized =
            normalize_available_languages(&strings(&["spa", "osd", "eng", "eng", "equ", "afr"]));
        assert_eq!(normalized, strings(&["afr", "eng", "spa"]));
    }

    #[test]
    fn constants_match_matrix() {
        assert_eq!(MAX_OCR_LANGUAGES, 4);
        assert_eq!(MIN_OCR_LANGUAGES, 1);
    }
}
