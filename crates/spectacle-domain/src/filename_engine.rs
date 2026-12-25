//! Filename formatting ported from `ExportManager::formattedFilename`
//! (`src/ExportManager.cpp`, snapshot 6.8.80).
//!
//! Date/time tokens are formatted through the [`DateTimeFormatter`] port: the Qt
//! shell injects a `QLocale::system()`-backed implementation to keep exact Qt
//! locale behavior, while tests/headless use [`EnglishDateTimeFormatter`] (which
//! matches Qt under `LC_ALL=C` for UTC timestamps).
//!
//! Sequential numbering and collision checks ask for file names through the
//! `list_files` callback so this crate stays free of filesystem IO.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Timelike, Utc, Weekday};
use regex::Regex;

use crate::filename::FILENAME_PLACEHOLDERS;

/// `ExportManager::Private::truncatedFilename` limit.
pub const MAX_FILENAME_LEN: usize = 230;

/// Port for date/time token formatting.
///
/// Mirrors `QLocale::system().toString(timestamp, token)` for tokens flagged
/// `IsQDateTime`. Returning `None` leaves the token untouched.
pub trait DateTimeFormatter {
    fn format_token(&self, timestamp: &DateTime<Utc>, token: &str) -> Option<String>;
}

/// English/C-locale implementation matching Qt 6.12.1 under `LC_ALL=C` for UTC
/// timestamps (see `fixtures/baseline/qt-date-tokens-c.txt`).
///
/// For non-UTC timestamps or localized output the shell must inject its own
/// formatter (e.g. backed by Qt `QLocale`).
#[derive(Debug, Clone, Copy, Default)]
pub struct EnglishDateTimeFormatter;

impl DateTimeFormatter for EnglishDateTimeFormatter {
    fn format_token(&self, ts: &DateTime<Utc>, token: &str) -> Option<String> {
        let ms = ts.timestamp_subsec_millis();
        let value = match token {
            "d" => ts.day().to_string(),
            "dd" => format!("{:02}", ts.day()),
            "ddd" => weekday_short(ts.weekday()).to_string(),
            "dddd" => weekday_long(ts.weekday()).to_string(),
            "M" => ts.month().to_string(),
            "MM" => format!("{:02}", ts.month()),
            "MMM" => month_short(ts.month()).to_string(),
            "MMMM" => month_long(ts.month()).to_string(),
            "yy" => format!("{:02}", ts.year().rem_euclid(100)),
            "yyyy" => format!("{:04}", ts.year()),
            "H" => ts.hour().to_string(),
            "HH" => format!("{:02}", ts.hour()),
            "m" => ts.minute().to_string(),
            "mm" => format!("{:02}", ts.minute()),
            "s" => ts.second().to_string(),
            "ss" => format!("{:02}", ts.second()),
            // Qt's QLocale::toString for "z"/"zz" uses no padding; "zzz" uses 3 digits.
            "z" | "zz" => ms.to_string(),
            "zzz" => format!("{:03}", ms),
            "AP" | "A" | "Ap" | "aP" => if ts.hour() < 12 { "AM" } else { "PM" }.to_string(),
            "ap" | "a" => if ts.hour() < 12 { "am" } else { "pm" }.to_string(),
            "t" => "UTC".to_string(),
            "tt" => "+0000".to_string(),
            "ttt" => "+00:00".to_string(),
            "tttt" => "Coordinated Universal Time".to_string(),
            _ => return None,
        };
        Some(value)
    }
}

fn weekday_short(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

fn weekday_long(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

fn month_short(month: u32) -> &'static str {
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    NAMES[(month.clamp(1, 12) - 1) as usize]
}

fn month_long(month: u32) -> &'static str {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    NAMES[(month.clamp(1, 12) - 1) as usize]
}

/// Format a filename template following `ExportManager::formattedFilename`.
///
/// * `save_location`: base directory used for `<#>` sequential numbering (pass
///   the same URL/path the C++ code receives as `saveLocation`).
/// * `list_files`: returns the file names in a directory (non-recursive). The
///   caller supplies it from the filesystem/adapter; tests can use a closure.
pub fn format_filename(
    name_template: &str,
    timestamp: Option<DateTime<Utc>>,
    window_title: Option<&str>,
    save_location: Option<&Path>,
    formatter: &dyn DateTimeFormatter,
    list_files: &mut dyn FnMut(&Path) -> Vec<String>,
) -> String {
    if name_template.is_empty() {
        return "Screenshot".to_string();
    }

    let mut result = name_template.to_string();
    let base_dir: Option<PathBuf> = save_location.map(Path::to_path_buf);

    // 1. <title>
    match window_title.filter(|title| !title.is_empty()) {
        Some(title) => {
            let title = title.replace('/', "_");
            result = result.replace("<title>", &title);
        }
        None => remove_placeholder_and_separators("<title>", &mut result),
    }

    // 2. Remove duplicate directory separators.
    let duplicate_slashes = Regex::new("/+").expect("regex /+ válido");
    result = duplicate_slashes.replace_all(&result, "/").into_owned();

    // 3. Date/time tokens (only when timestamp is valid).
    if let Some(ts) = timestamp {
        for placeholder in FILENAME_PLACEHOLDERS {
            if !placeholder.flags.is_qdatetime() {
                continue;
            }
            if let Some(replacement) = formatter.format_token(&ts, placeholder.token) {
                let token = placeholder.display_token();
                result = result.replace(&token, &replacement);
            }
        }
        // Manual 12-hour tokens (C++ uses timestamp.toString("hAP"/"hhAP").chopped(2)).
        let hour12 = match ts.hour() % 12 {
            0 => 12,
            h => h,
        };
        result = result.replace("<h>", &hour12.to_string());
        result = result.replace("<hh>", &format!("{hour12:02}"));
        result = result.replace("<UnixTime>", &ts.timestamp().to_string());
    }

    // 4. Sequential numbering <#>, <##>, ...
    let padding_re = Regex::new(r"<(#+)>").expect("regex <(#+)> válido");
    let padding_matches: Vec<String> = padding_re
        .find_iter(&result)
        .map(|m| m.as_str().to_string())
        .collect();

    if !padding_matches.is_empty() {
        // C++ builds the matching regex from the filename only (after last '/').
        let filename_only = result.rsplit('/').next().unwrap_or("");
        let mut filename_pattern = regex::escape(filename_only);
        for matched in &padding_matches {
            let pad_len = matched.len() - 2; // remove '<' and '>'
            let escaped = regex::escape(matched);
            let replacement = format!(r"(\d{{{pad_len},}})");
            filename_pattern = filename_pattern.replace(&escaped, &replacement);
        }

        // If the template contains a subdirectory, search there instead of baseDir.
        let search_dir: PathBuf = match result.rsplit_once('/') {
            Some((subdir, _)) => {
                let mut dir = base_dir.clone().unwrap_or_default();
                dir.push(subdir.trim_start_matches('/'));
                dir
            }
            None => base_dir.clone().unwrap_or_default(),
        };

        let mut highest_file_number: u64 = 0;
        if let Ok(file_number_re) = Regex::new(&filename_pattern) {
            for file_name in list_files(&search_dir) {
                if let Some(captures) = file_number_re.captures(&file_name)
                    && let Some(number) =
                        captures.get(1).and_then(|m| m.as_str().parse::<u64>().ok())
                {
                    highest_file_number = highest_file_number.max(number);
                }
            }
        }

        let next = highest_file_number.saturating_add(1);
        for matched in &padding_matches {
            let pad_len = matched.len() - 2;
            let padded = format!("{next:0pad_len$}");
            result = result.replace(matched, &padded);
        }
    }

    // 5. Trim leading/trailing '/' and fall back to "Screenshot".
    let trimmed = result.trim_start_matches('/').trim_end_matches('/');
    result = if trimmed.is_empty() {
        "Screenshot".to_string()
    } else {
        trimmed.to_string()
    };

    // 6. Truncate to MAX_FILENAME_LEN (C++ counts UTF-16 code units; for BMP
    // filenames this matches Rust chars, kept as chars for valid UTF-8 output).
    if result.chars().count() > MAX_FILENAME_LEN {
        result = result.chars().take(MAX_FILENAME_LEN).collect();
    }

    result
}

/// Port of `removePlaceholderAndSeparators` from ExportManager.cpp.
fn remove_placeholder_and_separators(placeholder: &str, string: &mut String) {
    if string.is_empty() || placeholder.is_empty() {
        return;
    }
    // Word symbols: \p{L}\p{M}\p{N}; separators exclude word symbols and path/token delimiters.
    let seps_before = r"[^\p{L}\p{M}\p{N}/>]+".to_string();
    let seps_after = r"[^\p{L}\p{M}\p{N}/<]+".to_string();
    let before_and_after = format!(r"{seps_before}?{placeholder}{seps_after}?");

    let whole = Regex::new(&format!("^{before_and_after}$")).expect("regex whole");
    if whole.is_match(string) {
        *string = string.replace(placeholder, "Screenshot");
        return;
    }

    let between_dirs = Regex::new(&format!("/{before_and_after}/")).expect("regex between");
    *string = between_dirs.replace_all(string, "/").into_owned();

    // Remove these first so text before the placeholder is more likely preserved.
    let after = Regex::new(&format!("{placeholder}{seps_after}")).expect("regex after");
    *string = after.replace_all(string, "").into_owned();

    let before = Regex::new(&format!("{seps_before}{placeholder}")).expect("regex before");
    *string = before.replace_all(string, "").into_owned();

    *string = string.replace(placeholder, "");
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::cell::RefCell;
    use std::fs;

    fn ts() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2019, 3, 22, 20, 43, 25).unwrap()
    }

    fn ts_ms() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2019, 3, 22, 20, 43, 25)
            .unwrap()
            .with_nanosecond(123_000_000)
            .unwrap()
    }

    fn fmt_no_files(
        template: &str,
        timestamp: Option<DateTime<Utc>>,
        title: Option<&str>,
    ) -> String {
        let mut no_files = |_p: &Path| Vec::<String>::new();
        format_filename(
            template,
            timestamp,
            title,
            None,
            &EnglishDateTimeFormatter,
            &mut no_files,
        )
    }

    #[test]
    fn strings_match_cpp_test_strings() {
        assert_eq!(fmt_no_files("Screenshot", None, None), "Screenshot");
        assert_eq!(fmt_no_files("", None, None), "Screenshot");
        assert_eq!(fmt_no_files("<", None, None), "<");
        assert_eq!(fmt_no_files(">", None, None), ">");
        assert_eq!(fmt_no_files("<>", None, None), "<>");
        assert_eq!(
            fmt_no_files("<notaplaceholder>", None, None),
            "<notaplaceholder>"
        );
    }

    #[test]
    fn date_tokens_match_qt_c_locale_golden_without_ms() {
        let timestamp = ts();
        for placeholder in FILENAME_PLACEHOLDERS {
            if placeholder.flags.is_qdatetime() {
                let expected = EnglishDateTimeFormatter
                    .format_token(&timestamp, placeholder.token)
                    .expect("token IsQDateTime deve ser formatável");
                assert_eq!(
                    fmt_no_files(&placeholder.display_token(), Some(timestamp), None),
                    expected,
                    "token {}",
                    placeholder.token
                );
            }
        }
        assert_eq!(fmt_no_files("<h>", Some(timestamp), None), "8");
        assert_eq!(fmt_no_files("<hh>", Some(timestamp), None), "08");
        assert_eq!(
            fmt_no_files("<UnixTime>", Some(timestamp), None),
            "1553287405"
        );
        // z/zz/zzz sem milissegundos: Qt C locale => 0, 0, 000.
        assert_eq!(
            fmt_no_files("<z>-<zz>-<zzz>", Some(timestamp), None),
            "0-0-000"
        );
    }

    #[test]
    fn date_tokens_match_qt_c_locale_golden_with_ms() {
        let timestamp = ts_ms();
        // Golden: fixtures/baseline/qt-date-tokens-c.txt (2019-03-22T20:43:25.123Z, LC_ALL=C).
        assert_eq!(fmt_no_files("<d>", Some(timestamp), None), "22");
        assert_eq!(fmt_no_files("<ddd>", Some(timestamp), None), "Fri");
        assert_eq!(fmt_no_files("<dddd>", Some(timestamp), None), "Friday");
        assert_eq!(fmt_no_files("<MMMM>", Some(timestamp), None), "March");
        assert_eq!(
            fmt_no_files("<z>-<zz>-<zzz>", Some(timestamp), None),
            "123-123-123"
        );
        assert_eq!(fmt_no_files("<AP>/<ap>", Some(timestamp), None), "PM/pm");
        assert_eq!(
            fmt_no_files("<t>/<tt>/<ttt>/<tttt>", Some(timestamp), None),
            "UTC/+0000/+00:00/Coordinated Universal Time"
        );
        assert_eq!(fmt_no_files("<h>:<hh>", Some(timestamp), None), "8:08");
        assert_eq!(
            fmt_no_files("<UnixTime>", Some(timestamp), None),
            "1553287405"
        );
    }

    #[test]
    fn date_tokens_without_timestamp_are_not_replaced() {
        assert_eq!(fmt_no_files("<yyyy><MM><dd>", None, None), "<yyyy><MM><dd>");
        assert_eq!(fmt_no_files("<h>:<mm>", None, None), "<h>:<mm>");
    }

    #[test]
    fn window_title_matches_cpp_comparisons() {
        // Ported from tests/FilenameTest.cpp::testWindowTitle.
        let comparisons: &[(&str, &str, &str)] = &[
            ("<title>", "Spectacle", "Screenshot"),
            ("_<title>_", "_Spectacle_", "_Screenshot_"),
            ("Before<title>After", "BeforeSpectacleAfter", "BeforeAfter"),
            (
                "Before_<title>_After",
                "Before_Spectacle_After",
                "Before_After",
            ),
            ("Before_<title>", "Before_Spectacle", "Before"),
            ("<title>_After", "Spectacle_After", "After"),
            ("<mm><title><ss>", "43Spectacle25", "4325"),
            ("<mm>_<title>_<ss>", "43_Spectacle_25", "43_25"),
            (
                "<mm>/<title>/<title>/<ss>",
                "43/Spectacle/Spectacle/25",
                "43/25",
            ),
            (
                "<mm>_<title>/<title>_<ss>",
                "43_Spectacle/Spectacle_25",
                "43/25",
            ),
            ("<mm>_/<title>/_<ss>", "43_/Spectacle/_25", "43_/_25"),
            ("<mm>_/_<title>_/_<ss>", "43_/_Spectacle_/_25", "43_/_25"),
            ("<mm>_/_<title>/_<ss>", "43_/_Spectacle/_25", "43_/_25"),
            ("<mm>_/<title>_/_<ss>", "43_/Spectacle_/_25", "43_/_25"),
            (
                "<mm>_<title>_/_<title>_/_<title>_<ss>",
                "43_Spectacle_/_Spectacle_/_Spectacle_25",
                "43_/_25",
            ),
        ];
        for (template, with_title, without_title) in comparisons {
            assert_eq!(
                fmt_no_files(template, Some(ts()), Some("Spectacle")),
                *with_title,
                "com título: {template}"
            );
            assert_eq!(
                fmt_no_files(template, Some(ts()), None),
                *without_title,
                "sem título: {template}"
            );
        }
    }

    #[test]
    fn title_slashes_are_replaced_and_duplicate_slashes_collapsed() {
        assert_eq!(
            fmt_no_files("A_<title>_B", None, Some("a/b/c")),
            "A_a_b_c_B"
        );
        assert_eq!(fmt_no_files("A//B///C", None, None), "A/B/C");
        assert_eq!(fmt_no_files("/A/B/", None, None), "A/B");
        assert_eq!(fmt_no_files("///", None, None), "Screenshot");
        assert_eq!(fmt_no_files("a/", Some(ts()), Some("")), "a");
        // Título vazio com separador entre diretórios.
        assert_eq!(fmt_no_files("dir/<title>/file", None, Some("")), "dir/file");
    }

    #[test]
    fn numbering_port_of_cpp_test_numbering() {
        let base = "spectacle_test_uniq";
        let cases = [
            ("<#>", "_1"),
            ("<##>", "_01"),
            ("<###>", "_001"),
            ("<####>", "_0001"),
            ("<#>_<##>_<###>", "_1_01_001"),
        ];
        for (token, expected_suffix) in cases {
            let template = format!("{base}_{token}");
            assert_eq!(
                fmt_no_files(&template, None, None),
                format!("{base}{expected_suffix}")
            );
        }

        let dir = tempfile::tempdir().unwrap();
        let list = |p: &Path| -> Vec<String> {
            fs::read_dir(p)
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default()
        };
        let format_in = |template: &str, list_files: &mut dyn FnMut(&Path) -> Vec<String>| {
            format_filename(
                template,
                None,
                None,
                Some(dir.path()),
                &EnglishDateTimeFormatter,
                list_files,
            )
        };

        fs::write(dir.path().join(format!("{base}_3.png")), b"").unwrap();
        let mut l = list;
        assert_eq!(
            format_in(&format!("{base}_<#>"), &mut l),
            format!("{base}_4")
        );
        fs::remove_file(dir.path().join(format!("{base}_3.png"))).unwrap();

        fs::write(dir.path().join(format!("{base}_0008")), b"").unwrap();
        assert_eq!(
            format_in(&format!("{base}_<####>"), &mut l),
            format!("{base}_0009")
        );
        fs::remove_file(dir.path().join(format!("{base}_0008"))).unwrap();

        fs::write(dir.path().join(format!("{base}_7_07_007")), b"").unwrap();
        assert_eq!(
            format_in(&format!("{base}_<#>_<##>_<###>"), &mut l),
            format!("{base}_8_08_008")
        );
        fs::remove_file(dir.path().join(format!("{base}_7_07_007"))).unwrap();
    }

    #[test]
    fn numbering_searches_subdirectory_of_template() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("shot_5.png"), b"").unwrap();
        fs::write(dir.path().join("shot_99.png"), b"").unwrap();
        let seen = RefCell::new(Vec::<PathBuf>::new());
        let result = format_filename(
            "sub/shot_<#>.png",
            None,
            None,
            Some(dir.path()),
            &EnglishDateTimeFormatter,
            &mut |p: &Path| {
                seen.borrow_mut().push(p.to_path_buf());
                fs::read_dir(p)
                    .map(|rd| {
                        rd.filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .collect()
                    })
                    .unwrap_or_default()
            },
        );
        assert_eq!(result, "sub/shot_6.png");
        assert_eq!(*seen.borrow(), vec![sub]);
    }

    #[test]
    fn combined_matches_cpp_test_combined() {
        let template = "App_<title>/Date_<yyyy><MM><dd>_Time_<hh>:<mm>:<ss><AP><notaplaceholder>";
        assert_eq!(
            fmt_no_files(template, Some(ts()), Some("Spectacle")),
            "App_Spectacle/Date_20190322_Time_08:43:25PM<notaplaceholder>"
        );
        assert_eq!(
            fmt_no_files(template, Some(ts()), None),
            "App/Date_20190322_Time_08:43:25PM<notaplaceholder>"
        );
    }

    #[test]
    fn truncates_to_230_chars() {
        let template = "A".repeat(300);
        let out = fmt_no_files(&template, None, None);
        assert_eq!(out.chars().count(), 230);
        assert!(out.chars().all(|c| c == 'A'));
        let exact = "B".repeat(230);
        assert_eq!(fmt_no_files(&exact, None, None), exact);
    }

    #[test]
    fn numbering_matches_only_filename_with_padding_and_ignores_low_numbers() {
        let mut files = |_p: &Path| {
            vec![
                "shot_0007.png".to_string(),
                "shot_8.png".to_string(),
                "shot_x.png".to_string(),
                "other_999.png".to_string(),
            ]
        };
        // <####> matches 4+ digits; "0007" (4 digits) is the highest valid match.
        let out = format_filename(
            "shot_<####>.png",
            None,
            None,
            Some(Path::new("/tmp")),
            &EnglishDateTimeFormatter,
            &mut files,
        );
        assert_eq!(out, "shot_0008.png");
    }

    #[test]
    fn custom_formatter_is_injected_for_locale_tokens() {
        struct PtBrFixture;
        impl DateTimeFormatter for PtBrFixture {
            fn format_token(&self, ts: &DateTime<Utc>, token: &str) -> Option<String> {
                match token {
                    "dddd" => Some("sexta-feira".into()),
                    "MMMM" => Some("março".into()),
                    "tttt" => Some("Horário Universal Coordenado".into()),
                    _ => EnglishDateTimeFormatter.format_token(ts, token),
                }
            }
        }
        let mut no_files = |_p: &Path| Vec::<String>::new();
        let out = format_filename(
            "<dddd>, <d> de <MMMM> de <yyyy> (<tttt>)",
            Some(ts()),
            None,
            None,
            &PtBrFixture,
            &mut no_files,
        );
        assert_eq!(
            out,
            "sexta-feira, 22 de março de 2019 (Horário Universal Coordenado)"
        );
    }

    #[test]
    fn golden_c_fixture_matches_formatter_for_all_tokens() {
        // Lê o golden gerado pelo Qt real (LC_ALL=C) e compara cada token.
        let golden = include_str!("../../../fixtures/baseline/qt-date-tokens-c.txt");
        let timestamp = ts_ms();
        let mut checked = 0;
        for line in golden.lines() {
            let Some((token, expected)) = line.split_once('=') else {
                continue;
            };
            if token == "locale" {
                continue;
            }
            if token == "h" || token == "hh" || token == "UnixTime" {
                continue; // manuais, cobertos em outro teste
            }
            if let Some(actual) = EnglishDateTimeFormatter.format_token(&timestamp, token) {
                assert_eq!(actual, expected, "token {token} divergente do golden C");
                checked += 1;
            }
        }
        assert_eq!(checked, 29, "esperava 29 tokens IsQDateTime no golden C");
    }
}
