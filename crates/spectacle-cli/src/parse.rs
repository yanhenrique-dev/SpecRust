//! clap-based parser for the Spectacle CLI.
//!
//! Parsing is done with `clap` (builder API); the rendered help/version/
//! author/license texts and error formatting follow `QCommandLineParser` /
//! `KAboutData` from the upstream C++ implementation.

use clap::builder::ArgAction;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, Command};

use crate::help::{author_text, license_text, render_help, render_help_all, version_text};
use crate::options::{Cli, OptionId};

/// Default binary name when `argv` is empty.
pub const DEFAULT_BIN_NAME: &str = "spectacle";

/// High-level action selected by the command line (help/about take precedence).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedAction {
    Help,
    HelpAll,
    Version,
    Author,
    License,
    Run(Cli),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub bin: String,
    pub action: ParsedAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliErrorKind {
    UnknownOption(String),
    MissingValue(String),
    UnexpectedValue(String),
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    pub kind: CliErrorKind,
}

impl CliError {
    pub fn unknown_option(name: impl Into<String>) -> Self {
        Self {
            kind: CliErrorKind::UnknownOption(name.into()),
        }
    }

    pub fn missing_value(option: impl Into<String>) -> Self {
        Self {
            kind: CliErrorKind::MissingValue(option.into()),
        }
    }

    pub fn unexpected_value(value: impl Into<String>) -> Self {
        Self {
            kind: CliErrorKind::UnexpectedValue(value.into()),
        }
    }

    pub fn other(message: impl Into<String>) -> Self {
        Self {
            kind: CliErrorKind::Other(message.into()),
        }
    }

    /// QCommandLineParser exit code on parse errors is 1.
    pub const fn exit_code(&self) -> i32 {
        1
    }

    /// Stderr line in the `<bin>: <message>` shape used by QCommandLineParser.
    pub fn message(&self, bin: &str) -> String {
        match &self.kind {
            CliErrorKind::UnknownOption(name) => format!("{bin}: Unknown option '{name}'.\n"),
            CliErrorKind::MissingValue(option) => {
                format!("{bin}: Missing value after '{option}'.\n")
            }
            CliErrorKind::UnexpectedValue(value) => {
                format!("{bin}: Unexpected value: {value}\n")
            }
            CliErrorKind::Other(message) => format!("{bin}: {message}\n"),
        }
    }
}

fn add_standard_args(command: Command) -> Command {
    command
        .arg(
            Arg::new("help")
                .short('h')
                .long("help")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("help-all")
                .long("help-all")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("version")
                .short('v')
                .long("version")
                .action(ArgAction::SetTrue),
        )
        .arg(Arg::new("author").long("author").action(ArgAction::SetTrue))
        .arg(
            Arg::new("license")
                .long("license")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("desktopfile")
                .long("desktopfile")
                .value_name("file name")
                .num_args(1)
                .action(ArgAction::Set),
        )
}

fn add_flag(
    command: Command,
    id: &'static str,
    short: Option<char>,
    long: &'static str,
) -> Command {
    let mut arg = Arg::new(id).long(long).action(ArgAction::SetTrue);
    if let Some(short) = short {
        arg = arg.short(short);
    }
    command.arg(arg)
}

fn add_value(
    command: Command,
    id: &'static str,
    short: Option<char>,
    long: &'static str,
    value_name: &'static str,
) -> Command {
    let mut arg = Arg::new(id)
        .long(long)
        .value_name(value_name)
        .num_args(1)
        .action(ArgAction::Set);
    if let Some(short) = short {
        arg = arg.short(short);
    }
    command.arg(arg)
}

fn build_command() -> Command {
    let mut command = Command::new(DEFAULT_BIN_NAME)
        .disable_help_flag(true)
        .disable_version_flag(true);
    command = add_standard_args(command);
    for id in OptionId::ALL {
        command = match id.value_name() {
            Some(value_name) => add_value(command, id.long(), id.short(), id.long(), value_name),
            None => add_flag(command, id.long(), id.short(), id.long()),
        };
    }
    // ADR-0012: legacy 6.8.4 alias, hidden from --help, emits a warning when
    // resolved.
    command.arg(
        Arg::new("transientonly")
            .short('t')
            .long("transientonly")
            .action(ArgAction::SetTrue)
            .hide(true),
    )
}

fn normalize_option_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_prefix = trimmed
        .strip_prefix("--")
        .unwrap_or_else(|| trimmed.strip_prefix('-').unwrap_or(trimmed));
    without_prefix
        .split(['=', ' ', '<'])
        .next()
        .unwrap_or(without_prefix)
        .to_string()
}

fn find_option_token(args: &[String], option_name: &str) -> Option<String> {
    let short = OptionId::ALL
        .iter()
        .find(|id| id.long() == option_name)
        .and_then(|id| id.short());
    for token in args.iter().skip(1) {
        if token == "--" {
            continue;
        }
        if let Some(long) = token.strip_prefix("--") {
            let name = long.split('=').next().unwrap_or(long);
            if name == option_name {
                return Some(token.split('=').next().unwrap_or(token).to_string());
            }
        } else if let Some(rest) = token.strip_prefix('-') {
            let mut chars = rest.chars();
            if let Some(flag) = chars.next()
                && Some(flag) == short
            {
                return Some(format!("-{flag}"));
            }
        }
    }
    None
}

fn context_string(error: &clap::Error, kind: ContextKind) -> Option<String> {
    match error.get(kind)? {
        ContextValue::String(value) => Some(value.clone()),
        ContextValue::StyledStr(value) => Some(value.to_string()),
        ContextValue::Strings(values) => Some(values.join(", ")),
        ContextValue::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn map_clap_error(error: clap::Error, args: &[String]) -> CliError {
    let kind = error.kind();
    let invalid_arg = context_string(&error, ContextKind::InvalidArg);
    match kind {
        ErrorKind::UnknownArgument => {
            let raw = invalid_arg.unwrap_or_default();
            if raw.starts_with('-') {
                CliError::unknown_option(normalize_option_name(&raw))
            } else if raw.is_empty() {
                CliError::other("Unknown option")
            } else {
                CliError::unexpected_value(raw)
            }
        }
        ErrorKind::InvalidValue | ErrorKind::NoEquals | ErrorKind::WrongNumberOfValues => {
            // clap reports a missing value for a value-taking option as
            // InvalidValue with an empty InvalidValue context.
            let name = invalid_arg
                .as_deref()
                .map(normalize_option_name)
                .unwrap_or_default();
            let token = find_option_token(args, &name)
                .or_else(|| invalid_arg.clone())
                .unwrap_or_else(|| format!("--{name}"));
            CliError::missing_value(token)
        }
        ErrorKind::TooManyValues | ErrorKind::TooFewValues => {
            let name = invalid_arg
                .as_deref()
                .map(normalize_option_name)
                .unwrap_or_default();
            clap::Error::raw(kind, format!("Invalid value for '{name}'"));
            CliError::other(format!("Invalid value for '{name}'"))
        }
        _ => {
            let message = error.to_string();
            let first_line = message
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("Invalid arguments")
                .trim_start_matches("error: ")
                .to_string();
            CliError::other(first_line)
        }
    }
}

fn flag(matches: &clap::ArgMatches, id: &str) -> bool {
    matches.get_flag(id)
}

fn value(matches: &clap::ArgMatches, id: &str) -> Option<String> {
    matches.get_one::<String>(id).cloned()
}

/// Parse an argv vector where `argv[0]` is the program name (like
/// `QCoreApplication::arguments()`).
pub fn parse_argv(args: &[String]) -> Result<Invocation, CliError> {
    if args.is_empty() {
        return Err(CliError::other("Missing program name"));
    }
    let bin = args[0].clone();
    let command = build_command();
    let matches = command
        .try_get_matches_from(args.iter().cloned())
        .map_err(|error| map_clap_error(error, args))?;

    if flag(&matches, "help") {
        return Ok(Invocation {
            bin,
            action: ParsedAction::Help,
        });
    }
    if flag(&matches, "help-all") {
        return Ok(Invocation {
            bin,
            action: ParsedAction::HelpAll,
        });
    }
    if flag(&matches, "version") {
        return Ok(Invocation {
            bin,
            action: ParsedAction::Version,
        });
    }
    if flag(&matches, "author") {
        return Ok(Invocation {
            bin,
            action: ParsedAction::Author,
        });
    }
    if flag(&matches, "license") {
        return Ok(Invocation {
            bin,
            action: ParsedAction::License,
        });
    }

    let cli = Cli {
        fullscreen: flag(&matches, OptionId::Fullscreen.long()),
        scaled: flag(&matches, OptionId::Scaled.long()),
        current: flag(&matches, OptionId::Current.long()),
        active_window: flag(&matches, OptionId::ActiveWindow.long()),
        window_under_cursor: flag(&matches, OptionId::WindowUnderCursor.long()),
        transient_only: flag(&matches, "transientonly"),
        region: flag(&matches, OptionId::Region.long()),
        record: value(&matches, OptionId::Record.long()),
        launch_only: flag(&matches, OptionId::LaunchOnly.long()),
        gui: flag(&matches, OptionId::Gui.long()),
        background: flag(&matches, OptionId::Background.long()),
        dbus: flag(&matches, OptionId::Dbus.long()),
        no_notify: flag(&matches, OptionId::NoNotify.long()),
        output: value(&matches, OptionId::Output.long()),
        delay: value(&matches, OptionId::Delay.long()),
        copy_image: flag(&matches, OptionId::CopyImage.long()),
        copy_path: flag(&matches, OptionId::CopyPath.long()),
        on_click: flag(&matches, OptionId::OnClick.long()),
        new_instance: flag(&matches, OptionId::NewInstance.long()),
        pointer: flag(&matches, OptionId::Pointer.long()),
        no_decoration: flag(&matches, OptionId::NoDecoration.long()),
        no_shadow: flag(&matches, OptionId::NoShadow.long()),
        edit_existing: value(&matches, OptionId::EditExisting.long()),
        release_capture: flag(&matches, OptionId::ReleaseCapture.long()),
        desktop_file: value(&matches, "desktopfile"),
    };
    Ok(Invocation {
        bin,
        action: ParsedAction::Run(cli),
    })
}

/// Render the output for a parsed invocation that does not run the app
/// (help/version/author/license). Returns `None` for `Run`.
pub fn render_meta_action(invocation: &Invocation) -> Option<String> {
    match invocation.action {
        ParsedAction::Help => Some(render_help(&invocation.bin)),
        ParsedAction::HelpAll => Some(render_help_all(&invocation.bin)),
        ParsedAction::Version => Some(version_text()),
        ParsedAction::Author => Some(author_text()),
        ParsedAction::License => Some(license_text().to_string()),
        ParsedAction::Run(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Invocation, CliError> {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse_argv(&owned)
    }

    fn run(args: &[&str]) -> Cli {
        match parse(args).expect("parse should succeed").action {
            ParsedAction::Run(cli) => cli,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn parses_every_snapshot_option() {
        let cli = run(&[
            "spectacle",
            "-f",
            "--scaled",
            "-m",
            "-a",
            "-u",
            "-r",
            "-R",
            "region",
            "-l",
            "-g",
            "-b",
            "-s",
            "-n",
            "-o",
            "out.png",
            "-d",
            "1500",
            "-c",
            "-C",
            "-w",
            "-i",
            "-p",
            "-e",
            "-S",
            "-E",
            "existing.png",
            "-k",
        ]);
        assert!(cli.fullscreen && cli.scaled && cli.current && cli.active_window);
        assert!(cli.window_under_cursor && cli.region);
        assert_eq!(cli.record.as_deref(), Some("region"));
        assert!(cli.launch_only && cli.gui && cli.background && cli.dbus && cli.no_notify);
        assert_eq!(cli.output.as_deref(), Some("out.png"));
        assert_eq!(cli.delay.as_deref(), Some("1500"));
        assert!(cli.copy_image && cli.copy_path && cli.on_click && cli.new_instance);
        assert!(cli.pointer && cli.no_decoration && cli.no_shadow);
        assert_eq!(cli.edit_existing.as_deref(), Some("existing.png"));
        assert!(cli.release_capture);
    }

    #[test]
    fn parses_long_option_variants_and_equals_values() {
        let cli = run(&[
            "spectacle",
            "--fullscreen",
            "--current",
            "--activewindow",
            "--windowundercursor",
            "--region",
            "--record=screen",
            "--output=file.png",
            "--delay=250",
            "--copy-image",
            "--copy-path",
            "--onclick",
            "--new-instance",
            "--pointer",
            "--no-decoration",
            "--no-shadow",
            "--edit-existing=/tmp/x.png",
            "--release-capture",
        ]);
        assert_eq!(cli.record.as_deref(), Some("screen"));
        assert_eq!(cli.output.as_deref(), Some("file.png"));
        assert_eq!(cli.delay.as_deref(), Some("250"));
        assert_eq!(cli.edit_existing.as_deref(), Some("/tmp/x.png"));
        assert!(cli.copy_image && cli.copy_path && cli.on_click && cli.release_capture);
    }

    #[test]
    fn parses_combined_short_flags_and_attached_value() {
        let short = run(&["spectacle", "-bfcn", "-Rscreen", "-oout.webm"]);
        assert!(short.background && short.fullscreen && short.copy_image && short.no_notify);
        assert_eq!(short.record.as_deref(), Some("screen"));
        assert_eq!(short.output.as_deref(), Some("out.webm"));
    }

    #[test]
    fn parses_legacy_transientonly_alias() {
        let cli = run(&["spectacle", "-t"]);
        assert!(cli.transient_only);
        let cli = run(&["spectacle", "--transientonly"]);
        assert!(cli.transient_only);
    }

    #[test]
    fn parses_each_short_option_individually() {
        type CliGetter = fn(&Cli) -> bool;
        let cases: &[(&str, CliGetter)] = &[
            ("-f", |c| c.fullscreen),
            ("-m", |c| c.current),
            ("-a", |c| c.active_window),
            ("-u", |c| c.window_under_cursor),
            ("-r", |c| c.region),
            ("-l", |c| c.launch_only),
            ("-g", |c| c.gui),
            ("-b", |c| c.background),
            ("-s", |c| c.dbus),
            ("-n", |c| c.no_notify),
            ("-c", |c| c.copy_image),
            ("-C", |c| c.copy_path),
            ("-w", |c| c.on_click),
            ("-i", |c| c.new_instance),
            ("-p", |c| c.pointer),
            ("-e", |c| c.no_decoration),
            ("-S", |c| c.no_shadow),
            ("-k", |c| c.release_capture),
        ];
        for (flag, getter) in cases {
            let cli = run(&["spectacle", flag]);
            assert!(getter(&cli), "short option {flag} not parsed");
        }
        assert!(run(&["spectacle", "-R", "r"]).record.is_some());
        assert_eq!(run(&["spectacle", "-o", "x"]).output.as_deref(), Some("x"));
        assert_eq!(run(&["spectacle", "-d", "10"]).delay.as_deref(), Some("10"));
        assert_eq!(
            run(&["spectacle", "-E", "x"]).edit_existing.as_deref(),
            Some("x")
        );
    }

    #[test]
    fn help_actions_have_precedence_and_use_bin_name() {
        let inv = parse(&["spectacle-rs", "--help"]).unwrap();
        assert_eq!(inv.bin, "spectacle-rs");
        assert_eq!(inv.action, ParsedAction::Help);
        assert!(
            render_meta_action(&inv)
                .unwrap()
                .starts_with("Usage: spectacle-rs [options]")
        );
        assert_eq!(
            parse(&["spectacle", "--help-all"]).unwrap().action,
            ParsedAction::HelpAll
        );
        assert_eq!(
            parse(&["spectacle", "-v"]).unwrap().action,
            ParsedAction::Version
        );
        assert_eq!(
            parse(&["spectacle", "--version"]).unwrap().action,
            ParsedAction::Version
        );
        assert_eq!(
            parse(&["spectacle", "--author"]).unwrap().action,
            ParsedAction::Author
        );
        assert_eq!(
            parse(&["spectacle", "--license"]).unwrap().action,
            ParsedAction::License
        );
    }

    #[test]
    fn desktopfile_option_is_stored_and_has_default_name() {
        let cli = run(&["spectacle", "--desktopfile", "foo.desktop"]);
        assert_eq!(cli.desktop_file.as_deref(), Some("foo.desktop"));
        assert_eq!(cli.desktop_file_name(), "foo.desktop");
        assert_eq!(run(&["spectacle"]).desktop_file_name(), "org.kde.spectacle");
    }

    #[test]
    fn unknown_options_report_upstream_style_error_and_exit_code() {
        let err = parse(&["spectacle", "-x"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::UnknownOption("x".to_string()));
        assert_eq!(err.exit_code(), 1);
        assert_eq!(err.message("spectacle"), "spectacle: Unknown option 'x'.\n");

        let err = parse(&["spectacle", "--unknown=1"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::UnknownOption("unknown".to_string()));
        assert_eq!(
            err.message("spectacle"),
            "spectacle: Unknown option 'unknown'.\n"
        );
    }

    #[test]
    fn missing_values_report_upstream_style_error() {
        let err = parse(&["spectacle", "-R"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::MissingValue("-R".to_string()));
        assert_eq!(
            err.message("spectacle"),
            "spectacle: Missing value after '-R'.\n"
        );

        let err = parse(&["spectacle", "--record"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::MissingValue("--record".to_string()));

        let err = parse(&["spectacle", "--output"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::MissingValue("--output".to_string()));

        let err = parse(&["spectacle", "-d"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::MissingValue("-d".to_string()));

        let err = parse(&["spectacle", "-o"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::MissingValue("-o".to_string()));
        assert_eq!(
            err.message("spectacle"),
            "spectacle: Missing value after '-o'.\n"
        );

        let err = parse(&["spectacle", "-E"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::MissingValue("-E".to_string()));

        let err = parse(&["spectacle", "--desktopfile"]).unwrap_err();
        assert_eq!(
            err.kind,
            CliErrorKind::MissingValue("--desktopfile".to_string())
        );
    }

    #[test]
    fn help_wins_over_run_options_but_not_parse_errors() {
        let inv = parse(&["spectacle", "-b", "-f", "--help"]).unwrap();
        assert_eq!(inv.action, ParsedAction::Help);
        let err = parse(&["spectacle", "--help", "--unknown"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::UnknownOption("unknown".to_string()));
    }

    #[test]
    fn unexpected_positional_value_is_rejected_with_exit_code_1() {
        let err = parse(&["spectacle", "foo"]).unwrap_err();
        assert_eq!(err.kind, CliErrorKind::UnexpectedValue("foo".to_string()));
        assert_eq!(err.exit_code(), 1);
        assert_eq!(
            err.message("spectacle"),
            "spectacle: Unexpected value: foo\n"
        );
    }

    #[test]
    fn empty_program_name_is_rejected() {
        assert!(parse(&[]).is_err());
    }
}
