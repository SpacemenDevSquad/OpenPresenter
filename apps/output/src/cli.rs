//! Command-line parsing.
//!
//! The output engine is normally started by the operator, with no options,
//! and controlled over the protocol (ADR-0005). The few options left are for
//! troubleshooting. Parsed by hand: a parser crate would add compile time
//! for no real gain (see ADR-0002).

use std::ffi::OsString;
use std::fmt;

/// Help text printed by `--help`.
pub const USAGE: &str = "\
OpenPresenter output engine

Shows slides fullscreen on the assigned displays. It is started and
controlled by the OpenPresenter operator app; you normally don't run it
yourself.

USAGE:
    openpresenter-output [--debug]
    openpresenter-output --list-displays

OPTIONS:
    --debug           Show frame times on screen and log more detail
    --list-displays   Print the connected displays and their screens, and exit
    -h, --help        Print this help and exit
    -V, --version     Print the version and exit

KEYS (on an output window; they act like the operator's):
    Right, Space, Page Down   Next slide
    Left, Page Up             Previous slide
    C                         Clear the text (press again to bring it back)
    B, .                      Black screen (press again to bring it back)
";

/// What the user asked the program to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Run and wait for the operator (the normal case).
    Serve {
        /// Show the frame-time overlay and log at debug level.
        debug: bool,
    },
    /// Print the connected displays and exit.
    ListDisplays,
    /// Print [`USAGE`] and exit.
    Help,
    /// Print the version and exit.
    Version,
}

/// A problem with the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// An option or argument that isn't recognized.
    Unknown(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(argument) => write!(formatter, "unknown argument `{argument}`"),
        }
    }
}

impl std::error::Error for CliError {}

/// Parses the arguments that follow the program name. `--help`,
/// `--version` and `--list-displays` win over `--debug`.
pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Action, CliError> {
    let mut debug = false;
    let mut list_displays = false;
    for argument in arguments {
        match argument.to_str() {
            Some("-h" | "--help") => return Ok(Action::Help),
            Some("-V" | "--version") => return Ok(Action::Version),
            Some("--list-displays") => list_displays = true,
            Some("--debug") => debug = true,
            _ => {
                return Err(CliError::Unknown(argument.to_string_lossy().into_owned()));
            }
        }
    }
    Ok(if list_displays {
        Action::ListDisplays
    } else {
        Action::Serve { debug }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(arguments: &[&str]) -> Result<Action, CliError> {
        parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_serves_the_operator() {
        assert_eq!(parse_strs(&[]), Ok(Action::Serve { debug: false }));
        assert_eq!(parse_strs(&["--debug"]), Ok(Action::Serve { debug: true }));
    }

    #[test]
    fn troubleshooting_options() {
        assert_eq!(parse_strs(&["--list-displays"]), Ok(Action::ListDisplays));
        assert_eq!(parse_strs(&["--help"]), Ok(Action::Help));
        assert_eq!(parse_strs(&["-V"]), Ok(Action::Version));
    }

    #[test]
    fn old_phase_2_options_are_refused() {
        // Slides and displays now come from the operator (ADR-0005).
        assert_eq!(
            parse_strs(&["songs.txt"]),
            Err(CliError::Unknown("songs.txt".into()))
        );
        assert_eq!(
            parse_strs(&["--assign"]),
            Err(CliError::Unknown("--assign".into()))
        );
    }
}
