//! Command-line parsing.
//!
//! Parsed by hand: there are only a few flags, and a parser crate would add
//! compile time for no real gain (see ADR-0002).

use crate::displays::DisplaySpec;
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

Shows slides from a text file fullscreen on every assigned display.
In the file, a blank line starts a new slide.

Displays are assigned to screens with --assign (saved in displays.toml).
Nothing is shown until at least one display is assigned or --display is
given. Assigned displays that are plugged in later get the output within
a second.

USAGE:
    openpresenter-output [OPTIONS] <FILE>
    openpresenter-output --list-displays
    openpresenter-output --assign <SCREEN> <DISPLAY>
    openpresenter-output --unassign <DISPLAY>

OPTIONS:
    --display <D>     Show on this display for this run only, ignoring
                      displays.toml. A number or name from --list-displays.
                      Repeat it for several displays.
    --fade-ms <MS>    Crossfade length in milliseconds, 0 for a cut (default: 500)
    --debug           Show frame times on screen and log more detail
    --list-displays   Print the connected displays and their screens, and exit

DISPLAY ASSIGNMENTS (saved in displays.toml, see --list-displays):
    --assign <SCREEN> <DISPLAY>
                      Put a display (number or name) on a screen such as
                      \"Audience\", creating the screen if needed, and exit
    --unassign <DISPLAY>
                      Remove a display from its screen and exit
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
    /// Save a display into a screen and exit.
    Assign {
        /// Screen name, such as "Audience".
        screen: String,
        /// The display to add.
        display: DisplaySpec,
    },
    /// Remove a display from its screen and exit.
    Unassign {
        /// The display to remove.
        display: DisplaySpec,
    },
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
    /// Displays given with `--display`, for this run only. Empty means
    /// "use the assignments in displays.toml".
    pub displays: Vec<DisplaySpec>,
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
    /// A command that must be used on its own was combined with something
    /// else.
    NotAlone(&'static str),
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
            Self::NotAlone(option) => write!(
                formatter,
                "`{option}` must be used on its own, without a slide file or other options"
            ),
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
    let mut displays = Vec::new();
    let mut fade = DEFAULT_FADE;
    let mut debug = false;
    let mut list_displays = false;
    let mut assignment: Option<Action> = None;
    let mut other_options = false;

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
            other_options = true;
            if file.is_some() {
                return Err(CliError::ExtraArgument(text.to_string()));
            }
            file = Some(PathBuf::from(argument));
            continue;
        }

        let (name, mut inline_value) = match text.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (text, None),
        };
        // The `=value` part is used for the first value only; further
        // values come from the following arguments.
        let mut take_value = |option: &'static str| -> Result<String, CliError> {
            match inline_value.take() {
                Some(value) => Ok(value),
                None => {
                    let value = arguments.next().ok_or(CliError::MissingValue(option))?;
                    value.into_string().map_err(CliError::NotUnicode)
                }
            }
        };
        if !matches!(name, "--assign" | "--unassign") {
            other_options = true;
        }

        match name {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--list-displays" => list_displays = true,
            "--assign" => {
                let screen = take_value("--assign")?;
                if screen.trim().is_empty() {
                    return Err(CliError::InvalidValue {
                        option: "--assign",
                        value: screen,
                        expected: "a screen name such as \"Audience\"",
                    });
                }
                let display = DisplaySpec::parse(&take_value("--assign")?);
                assignment = Some(Action::Assign { screen, display });
            }
            "--unassign" => {
                let display = DisplaySpec::parse(&take_value("--unassign")?);
                assignment = Some(Action::Unassign { display });
            }
            "--debug" => debug = true,
            "--display" => {
                displays.push(DisplaySpec::parse(&take_value("--display")?));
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

    if let Some(assignment) = assignment {
        if other_options {
            return Err(CliError::NotAlone(match assignment {
                Action::Assign { .. } => "--assign",
                _ => "--unassign",
            }));
        }
        return Ok(assignment);
    }
    if list_displays {
        return Ok(Action::ListDisplays);
    }
    Ok(Action::Show(ShowOptions {
        file: file.ok_or(CliError::MissingFile)?,
        displays,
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
                displays: Vec::new(),
                fade: DEFAULT_FADE,
                debug: false,
            }
        );
    }

    #[test]
    fn all_options_in_both_spellings() {
        let expected = ShowOptions {
            file: PathBuf::from("songs.txt"),
            displays: vec![DisplaySpec::Index(2)],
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
    fn assign_and_unassign() {
        assert_eq!(
            parse_strs(&["--assign", "Audience", "1"]),
            Ok(Action::Assign {
                screen: "Audience".into(),
                display: DisplaySpec::Index(1),
            })
        );
        assert_eq!(
            parse_strs(&["--assign=Audience", "SHARP DLP PJ"]),
            Ok(Action::Assign {
                screen: "Audience".into(),
                display: DisplaySpec::Label("SHARP DLP PJ".into()),
            })
        );
        assert_eq!(
            parse_strs(&["--unassign", "SHARP DLP PJ"]),
            Ok(Action::Unassign {
                display: DisplaySpec::Label("SHARP DLP PJ".into()),
            })
        );
    }

    #[test]
    fn assign_needs_both_values_and_must_be_alone() {
        assert_eq!(
            parse_strs(&["--assign", "Audience"]),
            Err(CliError::MissingValue("--assign"))
        );
        assert!(matches!(
            parse_strs(&["--assign", " ", "1"]),
            Err(CliError::InvalidValue { .. })
        ));
        assert_eq!(
            parse_strs(&["--assign", "Audience", "1", "songs.txt"]),
            Err(CliError::NotAlone("--assign"))
        );
        assert_eq!(
            parse_strs(&["--debug", "--unassign", "1"]),
            Err(CliError::NotAlone("--unassign"))
        );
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
        assert_eq!(
            show(&["--display", "EPSON PJ", "--display=0", "a.txt"]).displays,
            [DisplaySpec::Label("EPSON PJ".into()), DisplaySpec::Index(0)]
        );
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
