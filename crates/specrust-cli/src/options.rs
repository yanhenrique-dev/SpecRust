//! Parsed command-line values and the canonical option identifiers.

/// Number of options in the 6.8.80 snapshot (without standard KAboutData
/// options and without the deprecated 6.8.4 `-t/--transientonly` alias).
pub const OPTION_COUNT: usize = 23;

/// The 23 options in the exact order of `CommandLineOptions::allOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OptionId {
    Fullscreen,
    Scaled,
    Current,
    ActiveWindow,
    WindowUnderCursor,
    Region,
    Record,
    LaunchOnly,
    Gui,
    Background,
    Dbus,
    NoNotify,
    Output,
    Delay,
    CopyImage,
    CopyPath,
    OnClick,
    NewInstance,
    Pointer,
    NoDecoration,
    NoShadow,
    EditExisting,
    ReleaseCapture,
}

impl OptionId {
    pub const ALL: [OptionId; OPTION_COUNT] = [
        OptionId::Fullscreen,
        OptionId::Scaled,
        OptionId::Current,
        OptionId::ActiveWindow,
        OptionId::WindowUnderCursor,
        OptionId::Region,
        OptionId::Record,
        OptionId::LaunchOnly,
        OptionId::Gui,
        OptionId::Background,
        OptionId::Dbus,
        OptionId::NoNotify,
        OptionId::Output,
        OptionId::Delay,
        OptionId::CopyImage,
        OptionId::CopyPath,
        OptionId::OnClick,
        OptionId::NewInstance,
        OptionId::Pointer,
        OptionId::NoDecoration,
        OptionId::NoShadow,
        OptionId::EditExisting,
        OptionId::ReleaseCapture,
    ];

    pub const fn short(self) -> Option<char> {
        match self {
            OptionId::Fullscreen => Some('f'),
            OptionId::Scaled => None,
            OptionId::Current => Some('m'),
            OptionId::ActiveWindow => Some('a'),
            OptionId::WindowUnderCursor => Some('u'),
            OptionId::Region => Some('r'),
            OptionId::Record => Some('R'),
            OptionId::LaunchOnly => Some('l'),
            OptionId::Gui => Some('g'),
            OptionId::Background => Some('b'),
            OptionId::Dbus => Some('s'),
            OptionId::NoNotify => Some('n'),
            OptionId::Output => Some('o'),
            OptionId::Delay => Some('d'),
            OptionId::CopyImage => Some('c'),
            OptionId::CopyPath => Some('C'),
            OptionId::OnClick => Some('w'),
            OptionId::NewInstance => Some('i'),
            OptionId::Pointer => Some('p'),
            OptionId::NoDecoration => Some('e'),
            OptionId::NoShadow => Some('S'),
            OptionId::EditExisting => Some('E'),
            OptionId::ReleaseCapture => Some('k'),
        }
    }

    pub const fn long(self) -> &'static str {
        match self {
            OptionId::Fullscreen => "fullscreen",
            OptionId::Scaled => "scaled",
            OptionId::Current => "current",
            OptionId::ActiveWindow => "activewindow",
            OptionId::WindowUnderCursor => "windowundercursor",
            OptionId::Region => "region",
            OptionId::Record => "record",
            OptionId::LaunchOnly => "launchonly",
            OptionId::Gui => "gui",
            OptionId::Background => "background",
            OptionId::Dbus => "dbus",
            OptionId::NoNotify => "nonotify",
            OptionId::Output => "output",
            OptionId::Delay => "delay",
            OptionId::CopyImage => "copy-image",
            OptionId::CopyPath => "copy-path",
            OptionId::OnClick => "onclick",
            OptionId::NewInstance => "new-instance",
            OptionId::Pointer => "pointer",
            OptionId::NoDecoration => "no-decoration",
            OptionId::NoShadow => "no-shadow",
            OptionId::EditExisting => "edit-existing",
            OptionId::ReleaseCapture => "release-capture",
        }
    }

    /// Value name shown in help for options taking an argument.
    pub const fn value_name(self) -> Option<&'static str> {
        match self {
            OptionId::Record => Some("mode"),
            OptionId::Output => Some("fileName"),
            OptionId::Delay => Some("delayMsec"),
            OptionId::EditExisting => Some("existingFileName"),
            _ => None,
        }
    }
}

/// Parsed command-line options (QCommandLineParser booleans + string values).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cli {
    pub fullscreen: bool,
    pub scaled: bool,
    pub current: bool,
    pub active_window: bool,
    pub window_under_cursor: bool,
    /// Legacy 6.8.4 `-t/--transientonly` alias (ADR-0012); emits a
    /// deprecation warning and behaves as `--windowundercursor`.
    pub transient_only: bool,
    pub region: bool,
    pub record: Option<String>,
    pub launch_only: bool,
    pub gui: bool,
    pub background: bool,
    pub dbus: bool,
    pub no_notify: bool,
    pub output: Option<String>,
    pub delay: Option<String>,
    pub copy_image: bool,
    pub copy_path: bool,
    pub on_click: bool,
    pub new_instance: bool,
    pub pointer: bool,
    pub no_decoration: bool,
    pub no_shadow: bool,
    pub edit_existing: Option<String>,
    pub release_capture: bool,
    /// `--desktopfile <file name>` from KAboutData/QCommandLineParser.
    pub desktop_file: Option<String>,
}

impl Cli {
    pub fn is_set(&self, id: OptionId) -> bool {
        match id {
            OptionId::Fullscreen => self.fullscreen,
            OptionId::Scaled => self.scaled,
            OptionId::Current => self.current,
            OptionId::ActiveWindow => self.active_window,
            OptionId::WindowUnderCursor => self.window_under_cursor,
            OptionId::Region => self.region,
            OptionId::Record => self.record.is_some(),
            OptionId::LaunchOnly => self.launch_only,
            OptionId::Gui => self.gui,
            OptionId::Background => self.background,
            OptionId::Dbus => self.dbus,
            OptionId::NoNotify => self.no_notify,
            OptionId::Output => self.output.is_some(),
            OptionId::Delay => self.delay.is_some(),
            OptionId::CopyImage => self.copy_image,
            OptionId::CopyPath => self.copy_path,
            OptionId::OnClick => self.on_click,
            OptionId::NewInstance => self.new_instance,
            OptionId::Pointer => self.pointer,
            OptionId::NoDecoration => self.no_decoration,
            OptionId::NoShadow => self.no_shadow,
            OptionId::EditExisting => self.edit_existing.is_some(),
            OptionId::ReleaseCapture => self.release_capture,
        }
    }

    /// CLI options explicitly present (mirrors `parser.optionNames().size() > 0`).
    pub fn has_any_option(&self) -> bool {
        self.transient_only
            || self.desktop_file.is_some()
            || OptionId::ALL.iter().any(|id| self.is_set(*id))
    }

    /// Effective desktop file name for KAboutData integration.
    pub fn desktop_file_name(&self) -> &str {
        self.desktop_file
            .as_deref()
            .unwrap_or("org.specrust.SpecRust")
    }
}

/// Metadata for help rendering (standard options + 23 snapshot options).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpOption {
    pub short: Option<char>,
    pub long: &'static str,
    pub value_name: Option<&'static str>,
    pub description: &'static str,
}

impl HelpOption {
    pub fn display(&self) -> String {
        let mut result = String::new();
        if let Some(short) = self.short {
            result.push('-');
            result.push(short);
            result.push_str(", ");
        }
        result.push_str("--");
        result.push_str(self.long);
        if let Some(value) = self.value_name {
            result.push_str(" <");
            result.push_str(value);
            result.push('>');
        }
        result
    }
}

/// Standard `KAboutData::setupCommandLine` options, in QCommandLineParser order.
pub const STANDARD_HELP_OPTIONS: &[HelpOption] = &[
    HelpOption {
        short: Some('h'),
        long: "help",
        value_name: None,
        description: "Displays help on commandline options.",
    },
    HelpOption {
        short: None,
        long: "help-all",
        value_name: None,
        description: "Displays help, including generic Qt options.",
    },
    HelpOption {
        short: Some('v'),
        long: "version",
        value_name: None,
        description: "Displays version information.",
    },
    HelpOption {
        short: None,
        long: "author",
        value_name: None,
        description: "Show author information.",
    },
    HelpOption {
        short: None,
        long: "license",
        value_name: None,
        description: "Show license information.",
    },
    HelpOption {
        short: None,
        long: "desktopfile",
        value_name: Some("file name"),
        description: "The base file name of the desktop entry for this application.",
    },
];

/// The 23 snapshot options with their upstream help descriptions, in order.
pub const SNAPSHOT_HELP_OPTIONS: &[HelpOption] = &[
    HelpOption {
        short: Some('f'),
        long: "fullscreen",
        value_name: None,
        description: "Capture the entire desktop (default)",
    },
    HelpOption {
        short: None,
        long: "scaled",
        value_name: None,
        description: "When used with -f/--fullscreen, capture all screens scaled to the same size",
    },
    HelpOption {
        short: Some('m'),
        long: "current",
        value_name: None,
        description: "Capture the current monitor",
    },
    HelpOption {
        short: Some('a'),
        long: "activewindow",
        value_name: None,
        description: "Capture the active window",
    },
    HelpOption {
        short: Some('u'),
        long: "windowundercursor",
        value_name: None,
        description: "Capture the window currently under the cursor, including parents of pop-up menus",
    },
    HelpOption {
        short: Some('r'),
        long: "region",
        value_name: None,
        description: "Capture a rectangular region of the screen",
    },
    HelpOption {
        short: Some('R'),
        long: "record",
        value_name: Some("mode"),
        description: "Record the screen using the given mode. Modes:\n- r, region\n- s, screen\n- w, window",
    },
    HelpOption {
        short: Some('l'),
        long: "launchonly",
        value_name: None,
        description: "Launch SpecRust without taking a screenshot",
    },
    HelpOption {
        short: Some('g'),
        long: "gui",
        value_name: None,
        description: "Start in GUI mode (default)",
    },
    HelpOption {
        short: Some('b'),
        long: "background",
        value_name: None,
        description: "Take a screenshot and exit without showing the GUI",
    },
    HelpOption {
        short: Some('s'),
        long: "dbus",
        value_name: None,
        description: "Start in DBus-Activation mode",
    },
    HelpOption {
        short: Some('n'),
        long: "nonotify",
        value_name: None,
        description: "In background mode, do not pop up a notification when the screenshot is taken",
    },
    HelpOption {
        short: Some('o'),
        long: "output",
        value_name: Some("fileName"),
        description: "In background mode, save image to specified file",
    },
    HelpOption {
        short: Some('d'),
        long: "delay",
        value_name: Some("delayMsec"),
        description: "In background mode, delay before taking the shot (in milliseconds)",
    },
    HelpOption {
        short: Some('c'),
        long: "copy-image",
        value_name: None,
        description: "In background mode, copy screenshot image to clipboard, unless -o is also used.",
    },
    HelpOption {
        short: Some('C'),
        long: "copy-path",
        value_name: None,
        description: "In background mode, copy screenshot file path to clipboard",
    },
    HelpOption {
        short: Some('w'),
        long: "onclick",
        value_name: None,
        description: "Wait for a click before taking screenshot. Invalidates delay",
    },
    HelpOption {
        short: Some('i'),
        long: "new-instance",
        value_name: None,
        description: "Starts a new GUI instance of specrust without registering to DBus",
    },
    HelpOption {
        short: Some('p'),
        long: "pointer",
        value_name: None,
        description: "In background mode, include pointer in the screenshot",
    },
    HelpOption {
        short: Some('e'),
        long: "no-decoration",
        value_name: None,
        description: "In background mode, exclude decorations in the screenshot",
    },
    HelpOption {
        short: Some('S'),
        long: "no-shadow",
        value_name: None,
        description: "In background mode, exclude shadows in the screenshot",
    },
    HelpOption {
        short: Some('E'),
        long: "edit-existing",
        value_name: Some("existingFileName"),
        description: "Open and edit existing screenshot file",
    },
    HelpOption {
        short: Some('k'),
        long: "release-capture",
        value_name: None,
        description: "Accept region selection on click-and-release",
    },
];

/// Deprecated 6.8.4 alias, hidden from `--help`.
pub const TRANSIENT_ONLY_HELP_OPTION: HelpOption = HelpOption {
    short: Some('t'),
    long: "transientonly",
    value_name: None,
    description: "Capture the window currently under the cursor, excluding parents of pop-up menus",
};
