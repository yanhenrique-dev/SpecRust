//! Minimal KConfig INI reader/writer for `spectaclerc`.
//!
//! Values are stored as raw (still KConfig-escaped) strings so unknown keys
//! round-trip unchanged. Known typed keys are encoded/decoded by the settings
//! layer using helpers validated against real KConfig 6.33 output (see
//! `fixtures/baseline/kconfig-serialization-probe.rc`).

use std::collections::BTreeMap;

/// An in-memory KConfig simple-config file: `group -> key -> raw value`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KConfigFile {
    groups: BTreeMap<String, BTreeMap<String, String>>,
}

impl KConfigFile {
    /// Parse KConfig INI text leniently. Unknown groups/keys are preserved.
    /// Comments (`#`, `;`) and blank lines are ignored; malformed lines are skipped.
    pub fn parse(input: &str) -> Self {
        let mut file = Self::default();
        let mut current_group: Option<String> = None;
        for line in input.lines() {
            let line = line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                let group = trimmed[1..trimmed.len() - 1].to_string();
                file.groups.entry(group.clone()).or_default();
                current_group = Some(group);
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                if key.is_empty() {
                    continue;
                }
                let group = current_group.clone().unwrap_or_default();
                file.groups
                    .entry(group)
                    .or_default()
                    .insert(key.to_string(), value.to_string());
            }
        }
        file
    }

    /// Render canonical KConfig output: groups and keys sorted, one blank line
    /// between groups. Matches KConfig 6.33 ordering for the probed entries.
    pub fn render(&self) -> String {
        let mut out = String::new();
        let mut first_group = true;
        for (group, entries) in &self.groups {
            if group.is_empty() && entries.is_empty() {
                continue;
            }
            if !first_group {
                out.push('\n');
            }
            first_group = false;
            if !group.is_empty() {
                out.push('[');
                out.push_str(group);
                out.push_str("]\n");
            }
            for (key, value) in entries {
                out.push_str(key);
                out.push('=');
                out.push_str(value);
                out.push('\n');
            }
        }
        out
    }

    pub fn get_raw(&self, group: &str, key: &str) -> Option<&str> {
        self.groups
            .get(group)
            .and_then(|entries| entries.get(key))
            .map(String::as_str)
    }

    pub fn set_raw(&mut self, group: &str, key: &str, raw_value: impl Into<String>) {
        self.groups
            .entry(group.to_string())
            .or_default()
            .insert(key.to_string(), raw_value.into());
    }

    pub fn remove(&mut self, group: &str, key: &str) -> Option<String> {
        let entries = self.groups.get_mut(group)?;
        let removed = entries.remove(key);
        if entries.is_empty() {
            self.groups.remove(group);
        }
        removed
    }

    pub fn group(&self, group: &str) -> Option<&BTreeMap<String, String>> {
        self.groups.get(group)
    }

    pub fn group_mut(&mut self, group: &str) -> &mut BTreeMap<String, String> {
        self.groups.entry(group.to_string()).or_default()
    }

    /// Remove a whole group, returning its entries.
    pub fn remove_group(&mut self, group: &str) -> Option<BTreeMap<String, String>> {
        self.groups.remove(group)
    }

    /// KConfigGroup::writeEntry(new, readEntry(old)) + deleteEntry(old): the old
    /// value overwrites the new key (if any) and the old key is removed.
    pub fn rename_key(&mut self, group: &str, old_key: &str, new_key: &str) -> bool {
        if old_key == new_key {
            return false;
        }
        let Some(entries) = self.groups.get_mut(group) else {
            return false;
        };
        let Some(value) = entries.remove(old_key) else {
            return false;
        };
        entries.insert(new_key.to_string(), value);
        true
    }

    pub fn group_names(&self) -> impl Iterator<Item = &str> {
        self.groups.keys().map(String::as_str)
    }
}

/// Encode a single KConfig string value (KConfig escapes backslash, control
/// characters and leading/trailing spaces as `\s`).
pub fn encode_string(value: &str) -> String {
    encode_impl(value, false)
}

/// Encode a `QStringList` entry (items separated by unescaped commas; commas
/// inside items are escaped as `\,`).
pub fn encode_list<I, S>(items: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    items
        .into_iter()
        .map(|item| encode_impl(item.as_ref(), true))
        .collect::<Vec<_>>()
        .join(",")
}

fn encode_impl(value: &str, escape_comma: bool) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::with_capacity(value.len());
    for (index, ch) in chars.iter().copied().enumerate() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ' ' if index == 0 || index + 1 == chars.len() => out.push_str("\\s"),
            ',' if escape_comma => out.push_str("\\,"),
            other => out.push(other),
        }
    }
    out
}

/// Decode a single KConfig string value.
pub fn decode_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('s') => out.push(' '),
            Some(',') => out.push(','),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Decode a KConfig `QStringList` entry: split on unescaped commas, then
/// unescape each item. An empty raw value yields an empty list.
pub fn decode_list(raw: &str) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            current.push(ch);
            if let Some(next) = chars.next() {
                current.push(next);
            }
        } else if ch == ',' {
            segments.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    segments.push(current);
    segments
        .iter()
        .map(|segment| decode_string(segment))
        .collect()
}

/// Format a `QRectF` as KConfig does: `x,y,width,height` with trailing `.0`
/// omitted (e.g. `1.5,2.25,300,400`).
pub fn encode_rect(rect: [f64; 4]) -> String {
    rect.iter()
        .map(|value| encode_float(*value))
        .collect::<Vec<_>>()
        .join(",")
}

/// Parse `x,y,width,height`.
pub fn decode_rect(raw: &str) -> Option<[f64; 4]> {
    let values: Vec<f64> = raw
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if values.len() != 4 || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some([values[0], values[1], values[2], values[3]])
}

pub(crate) fn encode_float(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return format!("{value:.0}");
    }
    format!("{value}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_renders_kconfig_probe_fixture_exactly() {
        // Gerado pelo KConfig 6.33 real (ver fixtures/baseline/kconfig-serialization-probe.rc).
        let probe = include_str!("../../../fixtures/baseline/kconfig-serialization-probe.rc");
        let parsed = KConfigFile::parse(probe);
        assert_eq!(parsed.get_raw("Test", "plain"), Some("abc"));
        assert_eq!(
            parsed.get_raw("Test", "trail"),
            Some(r"\sleading and trailing\s")
        );
        assert_eq!(parsed.get_raw("Test", "rect"), Some("1.5,2.25,300,400"));
        assert_eq!(
            parsed.get_raw("Test", "url"),
            Some("file:///home/next/Imagens/Capturas de tela/")
        );
        assert_eq!(parsed.render(), probe);
    }

    #[test]
    fn round_trips_strings_like_kconfig_probe() {
        let cases = [
            ("abc", "abc"),
            ("a b c", "a b c"),
            (" leading and trailing ", r"\sleading and trailing\s"),
            ("a,b,c", "a,b,c"),
            ("line1\nline2", r"line1\nline2"),
            ("a\\b", r"a\\b"),
            (
                "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>",
                "Screenshot_<yyyy><MM><dd>_<HH><mm><ss>",
            ),
            ("", ""),
        ];
        for (decoded, encoded) in cases {
            assert_eq!(encode_string(decoded), encoded, "encode {decoded:?}");
            assert_eq!(decode_string(encoded), decoded, "decode {encoded:?}");
        }
        assert_eq!(decode_string(&encode_string("  x  ")), "  x  ");
        assert_eq!(decode_string(&encode_string("a\\nb")), "a\\nb");
        assert_eq!(decode_string(&encode_string("tab\there")), "tab\there");
    }

    #[test]
    fn round_trips_lists_including_commas_and_spaces() {
        let list = vec!["eng".to_string(), "pt_BR".to_string()];
        assert_eq!(encode_list(&list), "eng,pt_BR");
        assert_eq!(decode_list("eng,pt_BR"), list);
        let complex = vec![
            "a,b".to_string(),
            " leading".to_string(),
            "back\\slash".to_string(),
            "x".to_string(),
        ];
        let encoded = encode_list(&complex);
        assert_eq!(encoded, r"a\,b,\sleading,back\\slash,x");
        assert_eq!(decode_list(&encoded), complex);
        assert_eq!(decode_list(""), Vec::<String>::new());
        assert_eq!(decode_list("only"), vec!["only".to_string()]);
    }

    #[test]
    fn round_trips_rects_like_kconfig_probe() {
        assert_eq!(encode_rect([1.5, 2.25, 300.0, 400.0]), "1.5,2.25,300,400");
        assert_eq!(
            decode_rect("1.5,2.25,300,400"),
            Some([1.5, 2.25, 300.0, 400.0])
        );
        assert_eq!(encode_rect([0.0, -0.0, 0.5, 100.0]), "0,0,0.5,100");
        assert_eq!(decode_rect("0,0,0,0"), Some([0.0; 4]));
        assert_eq!(decode_rect("1,2,3"), None);
        assert_eq!(decode_rect("1,2,3,NaN"), None);
    }

    #[test]
    fn preserves_unknown_groups_and_keys_and_sorts_canonically() {
        let mut file =
            KConfigFile::parse("[Zeta]\nfoo=bar\n\n[General]\nunknownKey=keep\\sme\nB=2\nA=1\n");
        file.set_raw("General", "autoSaveImage", "true");
        let rendered = file.render();
        assert_eq!(
            rendered,
            "[General]\nA=1\nB=2\nautoSaveImage=true\nunknownKey=keep\\sme\n\n[Zeta]\nfoo=bar\n"
        );
        let reparsed = KConfigFile::parse(&rendered);
        assert_eq!(reparsed.get_raw("General", "unknownKey"), Some("keep\\sme"));
        assert_eq!(reparsed.get_raw("Zeta", "foo"), Some("bar"));
    }

    #[test]
    fn lenient_parse_ignores_comments_and_malformed_lines() {
        let file = KConfigFile::parse(
            "# comment\n; another\nstray-without-group\n[G]\nnoequals\nkey=value\n",
        );
        assert_eq!(file.get_raw("G", "key"), Some("value"));
        assert_eq!(file.get_raw("", "stray-without-group"), None);
        assert!(file.group("G").is_some());
    }

    #[test]
    fn remove_deletes_empty_group() {
        let mut file = KConfigFile::parse("[G]\nk=v\n[Other]\nx=y\n");
        assert_eq!(file.remove("G", "k"), Some("v".to_string()));
        assert!(file.group("G").is_none());
        assert_eq!(file.remove("G", "missing"), None);
        assert!(file.group("Other").is_some());
    }
}
