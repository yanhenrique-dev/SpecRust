//! Help/version/author/license texts (KAboutData + QCommandLineParser port).

use crate::options::{
    HelpOption, SNAPSHOT_HELP_OPTIONS, STANDARD_HELP_OPTIONS, TRANSIENT_ONLY_HELP_OPTION,
};

/// Rust application version (independente do 6.8.80 do upstream).
pub const APP_VERSION: &str = "3.0.0";
/// Versão do KDE Spectacle upstream usada como base de compatibilidade.
pub const BASE_VERSION: &str = "6.8.80";

/// Binary help description (`KAboutData::shortDescription`).
pub const SHORT_DESCRIPTION: &str = "KDE Screenshot Utility";

const DESCRIBE_COLUMN: usize = 42;
/// QCommandLineParser wraps the first line at 79 columns and continuation
/// lines at 80 columns (observed against the installed 6.8.4 English help).
const FIRST_WRAP_WIDTH: usize = 79 - DESCRIBE_COLUMN;
const WRAP_WIDTH: usize = 80 - DESCRIBE_COLUMN;

/// KAboutData equivalent for version/author/license/desktop-file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutData {
    pub component_name: String,
    pub display_name: String,
    pub version: String,
    pub short_description: String,
    pub desktop_file_name: String,
    pub authors: Vec<(&'static str, &'static str)>,
    pub bug_address: String,
    pub organization_domain: String,
    pub program_logo: String,
    pub license_name: String,
}

impl Default for AboutData {
    fn default() -> Self {
        Self {
            component_name: "specrust".to_string(),
            display_name: "SpecRust".to_string(),
            version: APP_VERSION.to_string(),
            short_description: SHORT_DESCRIPTION.to_string(),
            desktop_file_name: "org.specrust.SpecRust".to_string(),
            authors: vec![
                ("Boudhayan Gupta", "bgupta@kde.org"),
                ("David Redondo", "kde@david-redondo.de"),
                ("Noah Davis", "noahadvs@gmail.com"),
            ],
            bug_address: "https://bugs.kde.org".to_string(),
            organization_domain: "kde.org".to_string(),
            program_logo: "specrust".to_string(),
            license_name: "GPL v2".to_string(),
        }
    }
}

impl AboutData {
    /// Apply `--desktopfile <file name>` (KAboutData::setDesktopFileName).
    pub fn with_desktop_file(mut self, desktop_file: Option<&str>) -> Self {
        if let Some(name) = desktop_file {
            self.desktop_file_name = name.to_string();
        }
        self
    }
}

/// `--version` output: clear migration identity + upstream base version.
pub fn version_text() -> String {
    format!("specrust {APP_VERSION} (base Spectacle {BASE_VERSION})\n")
}

/// `--author` output (KAboutData::processCommandLine).
pub fn author_text() -> String {
    let about = AboutData::default();
    let mut out = String::from("SpecRust was written by:\n");
    for (name, email) in &about.authors {
        out.push_str(&format!("    {name} <{email}>\n"));
    }
    out.push_str(&format!(
        "Please use {} to report bugs.\n",
        about.bug_address
    ));
    out
}

/// `--license` output (GPL v2 text, KAboutLicense::GPL_V2).
pub fn license_text() -> &'static str {
    include_str!("gpl-2.0.txt")
}

fn wrap_line(line: &str, first_width: usize, width: usize) -> Vec<String> {
    if line.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut first = true;
    for word in line.split(' ') {
        let limit = if first { first_width } else { width };
        let candidate_len = if current.is_empty() {
            word.len()
        } else {
            current.len() + 1 + word.len()
        };
        if candidate_len > limit && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            first = false;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn render_option(out: &mut String, option: &HelpOption) {
    let display = option.display();
    let prefix = format!("  {display}");
    let pad = DESCRIBE_COLUMN.saturating_sub(prefix.len()).max(1);
    let mut lines = Vec::new();
    for (explicit_index, explicit_line) in option.description.split('\n').enumerate() {
        if explicit_index == 0 {
            lines.extend(wrap_line(explicit_line, FIRST_WRAP_WIDTH, WRAP_WIDTH));
        } else {
            lines.extend(wrap_line(explicit_line, WRAP_WIDTH, WRAP_WIDTH));
        }
    }
    for (index, line) in lines.iter().enumerate() {
        if index == 0 {
            out.push_str(&prefix);
            for _ in 0..pad {
                out.push(' ');
            }
            out.push_str(line);
        } else {
            for _ in 0..DESCRIBE_COLUMN {
                out.push(' ');
            }
            out.push_str(line);
        }
        out.push('\n');
    }
}

/// Qt generic options appended by `--help-all` (QGuiApplication/QtQml).
pub const QT_GENERIC_OPTIONS: &[HelpOption] = &[
    HelpOption {
        short: None,
        long: "qmljsdebugger",
        value_name: Some("value"),
        description: "Activates the QML/JS debugger with a specified port. The value must be of format port:1234[,block]. \"block\" makes the application wait for a connection.",
    },
    HelpOption {
        short: None,
        long: "platform",
        value_name: Some("platformName[:options]"),
        description: "QPA plugin. See QGuiApplication documentation for available options for each plugin.",
    },
    HelpOption {
        short: None,
        long: "platformpluginpath",
        value_name: Some("path"),
        description: "Path to the platform plugins.",
    },
    HelpOption {
        short: None,
        long: "platformtheme",
        value_name: Some("theme"),
        description: "Platform theme.",
    },
    HelpOption {
        short: None,
        long: "plugin",
        value_name: Some("plugin"),
        description: "Additional plugins to load, can be specified multiple times.",
    },
    HelpOption {
        short: None,
        long: "qwindowgeometry",
        value_name: Some("geometry"),
        description: "Window geometry for the main window, using the X11-syntax, like 100x100+50+50.",
    },
    HelpOption {
        short: None,
        long: "qwindowicon",
        value_name: Some("icon"),
        description: "Default window icon.",
    },
    HelpOption {
        short: None,
        long: "qwindowtitle",
        value_name: Some("title"),
        description: "Title of the first window.",
    },
    HelpOption {
        short: None,
        long: "reverse",
        value_name: None,
        description: "Sets the application's layout direction to Qt::RightToLeft (debugging helper).",
    },
    HelpOption {
        short: None,
        long: "session",
        value_name: Some("session"),
        description: "Restores the application from an earlier session.",
    },
];

/// Render `--help` matching the snapshot help (standard options + 23 options;
/// the legacy `-t/--transientonly` alias is hidden).
pub fn render_help(bin: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("Usage: {bin} [options]\n"));
    out.push_str(SHORT_DESCRIPTION);
    out.push_str("\n\nOptions:\n");
    for option in STANDARD_HELP_OPTIONS {
        render_option(&mut out, option);
    }
    for option in SNAPSHOT_HELP_OPTIONS {
        render_option(&mut out, option);
    }
    out
}

/// Render `--help-all`: `--help` plus the generic Qt options.
pub fn render_help_all(bin: &str) -> String {
    let mut out = render_help(bin);
    for option in QT_GENERIC_OPTIONS {
        render_option(&mut out, option);
    }
    out
}

/// Help line for an option id (`-R, --record <mode>`), used by tests/probe.
pub fn help_option_for_long(long: &str) -> Option<HelpOption> {
    STANDARD_HELP_OPTIONS
        .iter()
        .chain(SNAPSHOT_HELP_OPTIONS.iter())
        .chain(std::iter::once(&TRANSIENT_ONLY_HELP_OPTION))
        .copied()
        .find(|option| option.long == long)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::OptionId;

    fn option_marker(option: &HelpOption) -> String {
        match option.short {
            Some(short) => format!("  -{short}, --{}", option.long),
            None => format!("  --{}", option.long),
        }
    }

    #[test]
    fn help_contains_all_23_options_and_standard_options_in_order() {
        let help = render_help("specrust");
        let mut last = 0usize;
        for option in STANDARD_HELP_OPTIONS {
            let marker = option_marker(option);
            let pos = help
                .find(&marker)
                .unwrap_or_else(|| panic!("missing {marker}"));
            assert!(pos >= last, "option out of order: {}", option.long);
            last = pos;
        }
        for id in OptionId::ALL {
            let marker = format!("--{}", id.long());
            let pos = help
                .find(&marker)
                .unwrap_or_else(|| panic!("missing {marker}"));
            assert!(pos >= last, "option out of order: {}", id.long());
            last = pos;
        }
    }

    #[test]
    fn help_hides_deprecated_transientonly_alias() {
        let help = render_help("specrust");
        assert!(!help.contains("--transientonly"));
        assert!(!help.contains("-t,"));
        assert!(
            render_help("specrust")
                .starts_with("Usage: specrust [options]\nKDE Screenshot Utility\n\nOptions:\n")
        );
    }

    #[test]
    fn help_all_appends_qt_generic_options() {
        let help = render_help("specrust");
        let help_all = render_help_all("specrust");
        assert!(help_all.starts_with(&help));
        for option in QT_GENERIC_OPTIONS {
            assert!(help_all.contains(&format!("--{}", option.long)));
        }
        assert!(help_all.contains("--qmljsdebugger <value>"));
        assert!(help_all.contains("--session <session>"));
    }

    #[test]
    fn about_data_matches_main_cpp_metadata() {
        let about = AboutData::default();
        assert_eq!(about.component_name, "specrust");
        assert_eq!(about.display_name, "SpecRust");
        assert_eq!(about.version, "3.0.0");
        assert_eq!(about.short_description, "KDE Screenshot Utility");
        assert_eq!(about.desktop_file_name, "org.specrust.SpecRust");
        assert_eq!(about.bug_address, "https://bugs.kde.org");
        assert_eq!(about.organization_domain, "kde.org");
        assert_eq!(about.program_logo, "specrust");
        assert_eq!(about.license_name, "GPL v2");
        assert_eq!(
            about.authors,
            vec![
                ("Boudhayan Gupta", "bgupta@kde.org"),
                ("David Redondo", "kde@david-redondo.de"),
                ("Noah Davis", "noahadvs@gmail.com"),
            ]
        );
        assert!(license_text().contains("GNU GENERAL PUBLIC LICENSE"));
    }

    #[test]
    fn help_wraps_descriptions_at_80_columns_with_42_column_indent() {
        let help = render_help("specrust");
        for line in help.lines() {
            assert!(line.len() <= 80, "line too long ({}): {line}", line.len());
        }
        assert!(help.contains(
            "  -f, --fullscreen                        Capture the entire desktop (default)\n"
        ));
        assert!(help.contains(
            "  -R, --record <mode>                     Record the screen using the given\n                                          mode. Modes:\n                                          - r, region\n                                          - s, screen\n                                          - w, window\n"
        ));
    }

    #[test]
    fn help_matches_snapshot_order_for_value_placeholders() {
        let help = render_help("specrust");
        assert!(help.contains("-R, --record <mode>"));
        assert!(help.contains("-o, --output <fileName>"));
        assert!(help.contains("-d, --delay <delayMsec>"));
        assert!(help.contains("-E, --edit-existing <existingFileName>"));
        assert!(help.contains("--desktopfile <file name>"));
    }

    #[test]
    fn version_text_is_clear_about_rust_version_and_base() {
        let version = version_text();
        assert!(version.starts_with("specrust 3.0.0"));
        assert!(version.contains("base Spectacle 6.8.80"));
        assert!(version.ends_with('\n'));
    }

    #[test]
    fn author_text_matches_upstream_oracle() {
        assert_eq!(
            author_text(),
            "SpecRust was written by:\n    Boudhayan Gupta <bgupta@kde.org>\n    David Redondo <kde@david-redondo.de>\n    Noah Davis <noahadvs@gmail.com>\nPlease use https://bugs.kde.org to report bugs.\n"
        );
    }

    #[test]
    fn license_text_is_gpl_v2() {
        let license = license_text();
        assert!(license.starts_with("This program is distributed under the terms of the GPL v2."));
        assert!(license.contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(license.contains("Version 2, June 1991"));
    }

    #[test]
    fn about_data_applies_desktop_file_override() {
        let about = AboutData::default().with_desktop_file(Some("org.example.SpecRust"));
        assert_eq!(about.desktop_file_name, "org.example.SpecRust");
        assert_eq!(
            AboutData::default().desktop_file_name,
            "org.specrust.SpecRust"
        );
    }
}
