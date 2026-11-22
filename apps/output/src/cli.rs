//! Command-line parsing.
//!
//! Parsed by hand: there are only a few flags, and a parser crate would add
//! compile time for no real gain (see ADR-0002).

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// Crossfade length when `--fade-ms` is not given.
pub const DEFAULT_FADE: Duration = Duration::from_millis(500);

/// Longest allowed crossfade. Anything longer is almost certainly a typo.
const MAX_FADE_MS: u64 = 10_000;

/// Help text printed by `--help`.
pub const USAGE: &str = "\
OpenPresenter output engine

Shows slides from a text file fullscreen on one display.
In the file, a blank line starts a new slide.

USAGE:
    openpresenter-output [OPTIONS] <FILE>
    openpresenter-output --list-displays

OPTIONS:
    --display <N>     Display to use, numbered as in --list-displays (default: 0)
    --fade-ms <MS>    Crossfade length in milliseconds, 0 for a cut (default: 500)
    --debug           Show frame times on screen and log more detail
    --list-displays   Print the connected displays and exit
    -h, --help        Print this help and exit
    -V, --version     Print the version and exit

KEYS:
    Right, Space      Next slide
    Left              Previous slide
    C                 Clear the text (press again to bring it back)
    B                 Black screen (press again to bring it back)
    Esc               Quit

  Presentation clickers:
    Page Down         Next slide
    Page Up           Previous slide
    .                 Black screen (the clicker's \"blank\" button)
";

/// What the user asked the program to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Show slides from a file.
    Show(ShowOptions),
    /// Print the connected displays and exit.
    ListDisplays,
    /// Print [`USAGE`] and exit.
    Help,
    /// Print the version and exit.
    Version,
}

/// Options for showing slides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowOptions {
    /// Text file to load slides from.
    pub file: PathBuf,
    /// Index of the display to go fullscreen on (as in `--list-displays`).
    pub display_index: usize,
    /// Crossfade length. Zero means cut.
    pub fade: Duration,
    /// Show the frame-time overlay and log at debug level.
    pub debug: bool,
}

/// A problem with the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// An option that isn't recognized.
    UnknownOption(String),
    /// An option that needs a value was given none.
    MissingValue(&'static str),
    /// An option's value is not valid.
    InvalidValue {
        /// The option.
        option: &'static str,
        /// The value given.
        value: String,
        /// What a valid value looks like.
        expected: &'static str,
    },
    /// No slide file was given.
    MissingFile,
    /// More than one slide file was given.
    ExtraArgument(String),
    /// An argument that isn't valid UTF-8 where text was required.
    NotUnicode(OsString),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOption(option) => write!(formatter, "unknown option `{option}`"),
            Self::MissingValue(option) => write!(formatter, "`{option}` needs a value"),
            Self::InvalidValue {
                option,
                value,
                expected,
            } => write!(
                formatter,
                "invalid value `{value}` for `{option}`: expected {expected}"
            ),
            Self::MissingFile => write!(formatter, "no slide file given"),
            Self::ExtraArgument(argument) => {
                write!(formatter, "unexpected extra argument `{argument}`")
            }
            Self::NotUnicode(argument) => {
                write!(formatter, "argument is not valid text: {argument:?}")
            }
        }
    }
}

impl std::error::Error for CliError {}

/// Parses the arguments that follow the program name.
///
/// Options may be written `--display 1` or `--display=1`. `--help`,
/// `--version` and `--list-displays` win over everything else.
pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Action, CliError> {
    let mut file = None;
    let mut display_index = 0;
    let mut fade = DEFAULT_FADE;
    let mut debug = false;
    let mut list_displays = false;

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        // A file name may not be valid UTF-8 on some systems, so only
        // require text for things that look like options.
        let Some(text) = argument.to_str() else {
            if file.is_some() {
                return Err(CliError::ExtraArgument(
                    argument.to_string_lossy().into_owned(),
                ));
            }
            file = Some(PathBuf::from(argument));
            continue;
        };
        if !text.starts_with('-') || text == "-" {
            if file.is_some() {
                return Err(CliError::ExtraArgument(text.to_string()));
            }
            file = Some(PathBuf::from(argument));
            continue;
        }

        let (name, inline_value) = match text.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (text, None),
        };
        let mut take_value = |option: &'static str| -> Result<String, CliError> {
            match inline_value.clone() {
                Some(value) => Ok(value),
                None => {
                    let value = arguments.next().ok_or(CliError::MissingValue(option))?;
                    value.into_string().map_err(CliError::NotUnicode)
                }
            }
        };

        match name {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--list-displays" => list_displays = true,
            "--debug" => debug = true,
            "--display" => {
                let value = take_value("--display")?;
                display_index = value.parse().map_err(|_| CliError::InvalidValue {
                    option: "--display",
                    value,
                    expected: "a display number such as 0 or 1",
                })?;
            }
            "--fade-ms" => {
                let value = take_value("--fade-ms")?;
                let milliseconds = value
                    .parse::<u64>()
                    .ok()
                    .filter(|milliseconds| *milliseconds <= MAX_FADE_MS)
                    .ok_or(CliError::InvalidValue {
                        option: "--fade-ms",
                        value,
                        expected: "a whole number of milliseconds from 0 to 10000",
                    })?;
                fade = Duration::from_millis(milliseconds);
            }
            _ => return Err(CliError::UnknownOption(name.to_string())),
        }
    }

    if list_displays {
        return Ok(Action::ListDisplays);
    }
    Ok(Action::Show(ShowOptions {
        file: file.ok_or(CliError::MissingFile)?,
        display_index,
        fade,
        debug,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(arguments: &[&str]) -> Result<Action, CliError> {
        parse(arguments.iter().map(OsString::from))
    }

    fn show(arguments: &[&str]) -> ShowOptions {
        match parse_strs(arguments) {
            Ok(Action::Show(options)) => options,
            other => panic!("expected Show, got {other:?}"),
        }
    }

    #[test]
    fn file_alone_uses_defaults() {
        assert_eq!(
            show(&["songs.txt"]),
            ShowOptions {
                file: PathBuf::from("songs.txt"),
                display_index: 0,
                fade: DEFAULT_FADE,
                debug: false,
            }
        );
    }

    #[test]
    fn all_options_in_both_spellings() {
        let expected = ShowOptions {
            file: PathBuf::from("songs.txt"),
            display_index: 2,
            fade: Duration::from_millis(250),
            debug: true,
        };
        assert_eq!(
            show(&["--display", "2", "--fade-ms", "250", "--debug", "songs.txt"]),
            expected
        );
        assert_eq!(
            show(&["songs.txt", "--display=2", "--fade-ms=250", "--debug"]),
            expected
        );
    }

    #[test]
    fn zero_fade_means_cut() {
        assert_eq!(show(&["--fade-ms", "0", "a.txt"]).fade, Duration::ZERO);
    }

    #[test]
    fn help_version_and_list_need_no_file() {
        assert_eq!(parse_strs(&["--help"]), Ok(Action::Help));
        assert_eq!(parse_strs(&["-h"]), Ok(Action::Help));
        assert_eq!(parse_strs(&["-V"]), Ok(Action::Version));
        assert_eq!(parse_strs(&["--list-displays"]), Ok(Action::ListDisplays));
    }

    #[test]
    fn missing_file_is_an_error() {
        assert_eq!(parse_strs(&[]), Err(CliError::MissingFile));
        assert_eq!(parse_strs(&["--debug"]), Err(CliError::MissingFile));
    }

    #[test]
    fn bad_input_is_reported() {
        assert_eq!(
            parse_strs(&["--displya", "1", "a.txt"]),
            Err(CliError::UnknownOption("--displya".into()))
        );
        assert_eq!(
            parse_strs(&["a.txt", "--display"]),
            Err(CliError::MissingValue("--display"))
        );
        assert!(matches!(
            parse_strs(&["--display", "two", "a.txt"]),
            Err(CliError::InvalidValue { .. })
        ));
        assert!(matches!(
            parse_strs(&["--fade-ms", "99999", "a.txt"]),
            Err(CliError::InvalidValue { .. })
        ));
        assert_eq!(
            parse_strs(&["a.txt", "b.txt"]),
            Err(CliError::ExtraArgument("b.txt".into()))
        );
    }
}
