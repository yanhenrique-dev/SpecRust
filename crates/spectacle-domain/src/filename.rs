//! Filename placeholder metadata mirrored from `ExportManager::filenamePlaceholders`
//! (`src/ExportManager.cpp`). The formatting engine (locale-aware dates, <title>
//! cleanup, sequential <#> numbering, truncation) lands in F1 and must reuse
//! this table as the single source of truth.

/// Flags from `ExportManager::Placeholder::Flag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceholderFlags(u32);

impl PlaceholderFlags {
    pub const OTHER: Self = Self(0);
    pub const DATE: Self = Self(1);
    pub const TIME: Self = Self(1 << 1);
    pub const EXTRA: Self = Self(1 << 28);
    pub const HIDDEN: Self = Self(1 << 29);
    pub const IS_QDATETIME: Self = Self(1 << 30);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
    pub const fn is_extra(self) -> bool {
        self.contains(Self::EXTRA)
    }
    pub const fn is_hidden(self) -> bool {
        self.contains(Self::HIDDEN)
    }
    pub const fn is_qdatetime(self) -> bool {
        self.contains(Self::IS_QDATETIME)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placeholder {
    pub flags: PlaceholderFlags,
    /// Token without angle brackets, e.g. `"yyyy"`, `"UnixTime"`, `"title"`, `"#"`.
    pub token: &'static str,
    /// Description key (en/pt-BR used by tests); empty for hidden aliases.
    pub description_en: &'static str,
}

impl Placeholder {
    pub fn display_token(&self) -> String {
        format!("<{}>", self.token)
    }
}

use PlaceholderFlags as F;

/// The 34 placeholders in the exact C++ order.
pub const FILENAME_PLACEHOLDERS: &[Placeholder] = &[
    Placeholder {
        flags: F::DATE.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "d",
        description_en: "Day (1–31)",
    },
    Placeholder {
        flags: F::DATE.union(F::IS_QDATETIME),
        token: "dd",
        description_en: "Day (01–31)",
    },
    Placeholder {
        flags: F::DATE.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "ddd",
        description_en: "Day (short name)",
    },
    Placeholder {
        flags: F::DATE.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "dddd",
        description_en: "Day (long name)",
    },
    Placeholder {
        flags: F::DATE.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "M",
        description_en: "Month (1–12)",
    },
    Placeholder {
        flags: F::DATE.union(F::IS_QDATETIME),
        token: "MM",
        description_en: "Month (01–12)",
    },
    Placeholder {
        flags: F::DATE.union(F::IS_QDATETIME),
        token: "MMM",
        description_en: "Month (short name)",
    },
    Placeholder {
        flags: F::DATE.union(F::IS_QDATETIME),
        token: "MMMM",
        description_en: "Month (long name)",
    },
    Placeholder {
        flags: F::DATE.union(F::IS_QDATETIME),
        token: "yy",
        description_en: "Year (2 digit)",
    },
    Placeholder {
        flags: F::DATE.union(F::IS_QDATETIME),
        token: "yyyy",
        description_en: "Year (4 digit)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "H",
        description_en: "Hour (0–23)",
    },
    Placeholder {
        flags: F::TIME.union(F::IS_QDATETIME),
        token: "HH",
        description_en: "Hour (00–23)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA),
        token: "h",
        description_en: "Hour (1–12)",
    },
    Placeholder {
        flags: F::TIME,
        token: "hh",
        description_en: "Hour (01–12)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "m",
        description_en: "Minute (0–59)",
    },
    Placeholder {
        flags: F::TIME.union(F::IS_QDATETIME),
        token: "mm",
        description_en: "Minute (00–59)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "s",
        description_en: "Second (0–59)",
    },
    Placeholder {
        flags: F::TIME.union(F::IS_QDATETIME),
        token: "ss",
        description_en: "Second (00–59)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "z",
        description_en: "Millisecond (0–999)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "zz",
        description_en: "",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "zzz",
        description_en: "Millisecond (000–999)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "AP",
        description_en: "AM/PM",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "A",
        description_en: "",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "ap",
        description_en: "am/pm",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "a",
        description_en: "",
    },
    Placeholder {
        flags: F::TIME.union(F::IS_QDATETIME),
        token: "Ap",
        description_en: "AM/PM or am/pm (localized)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "aP",
        description_en: "",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "t",
        description_en: "Timezone (short name)",
    },
    Placeholder {
        flags: F::TIME.union(F::IS_QDATETIME),
        token: "tt",
        description_en: "Timezone offset (±0000)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "ttt",
        description_en: "Timezone offset (±00:00)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "tttt",
        description_en: "Timezone (long name)",
    },
    Placeholder {
        flags: F::TIME.union(F::EXTRA).union(F::IS_QDATETIME),
        token: "UnixTime",
        description_en: "Seconds since the Unix epoch",
    },
    Placeholder {
        flags: F::OTHER,
        token: "title",
        description_en: "Window Title",
    },
    Placeholder {
        flags: F::OTHER,
        token: "#",
        description_en: "Sequential numbering, padded by inserting additional '#' characters",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_34_unique_tokens_in_cpp_order() {
        assert_eq!(FILENAME_PLACEHOLDERS.len(), 34);
        let mut seen = std::collections::BTreeSet::new();
        for p in FILENAME_PLACEHOLDERS {
            assert!(seen.insert(p.token), "token duplicado: {}", p.token);
        }
        let tokens: Vec<&str> = FILENAME_PLACEHOLDERS.iter().map(|p| p.token).collect();
        assert_eq!(tokens.first(), Some(&"d"));
        assert_eq!(tokens.last(), Some(&"#"));
        assert_eq!(&tokens[30..], &["tttt", "UnixTime", "title", "#"]);
    }

    #[test]
    fn hidden_aliases_and_visible_flags_match_cpp() {
        let hidden: Vec<&str> = FILENAME_PLACEHOLDERS
            .iter()
            .filter(|p| p.flags.is_hidden())
            .map(|p| p.token)
            .collect();
        // No C++ snapshot, flags Hidden não são usados em nenhum placeholder (todos aparecem na UI).
        assert!(hidden.is_empty());
        let extras: Vec<&str> = FILENAME_PLACEHOLDERS
            .iter()
            .filter(|p| p.flags.is_extra())
            .map(|p| p.token)
            .collect();
        assert_eq!(extras.len(), 20);
        // h/hh não são IsQDateTime (formatação manual 12h no C++).
        let h = FILENAME_PLACEHOLDERS
            .iter()
            .find(|p| p.token == "h")
            .unwrap();
        let hh = FILENAME_PLACEHOLDERS
            .iter()
            .find(|p| p.token == "hh")
            .unwrap();
        assert!(!h.flags.is_qdatetime());
        assert!(!hh.flags.is_qdatetime());
    }

    #[test]
    fn display_tokens_use_angle_brackets() {
        let title = FILENAME_PLACEHOLDERS
            .iter()
            .find(|p| p.token == "title")
            .unwrap();
        assert_eq!(title.display_token(), "<title>");
        let hash = FILENAME_PLACEHOLDERS
            .iter()
            .find(|p| p.token == "#")
            .unwrap();
        assert_eq!(hash.display_token(), "<#>");
    }
}
