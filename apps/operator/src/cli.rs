//! Command-line parsing.

use std::ffi::OsString;
use std::path::PathBuf;

/// Help text printed by `--help`.
pub(crate) const USAGE: &str = "\
OpenPresenter

USAGE:
    openpresenter [--debug] [FILE...]

    FILE is a playlist (.opp, .opb), deck (.opd), library (.oplib) or
    macro (.opm) to open. If OpenPresenter is already running, it opens
    them instead.

OPTIONS:
    --debug       Log more detail (also starts the output engine with --debug)
    -h, --help    Print this help and exit
    -V, --version Print the version and exit
";

/// The version this build reports: the one the packaging scripts built
/// it as (`OPENPRESENTER_VERSION`, ADR-0017), or `Cargo.toml`'s for a plain
/// `cargo build`.
pub(crate) const VERSION: &str = match option_env!("OPENPRESENTER_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// What the user asked the program to do.
pub(crate) enum Action {
    /// Open the window (and these files).
    Run {
        /// Log more detail.
        debug: bool,
        /// OpenPresenter started this copy to take over from itself.
        restarted: bool,
        files: Vec<PathBuf>,
    },
    Help,
    Version,
    /// An option there is no such thing as.
    Unknown(String),
}

/// Reads the arguments, without the program's name.
pub(crate) fn parse(arguments: impl Iterator<Item = OsString>) -> Action {
    let mut debug = false;
    let mut restarted = false;
    let mut files = Vec::new();
    for argument in arguments {
        match argument.to_str() {
            Some("-h" | "--help") => return Action::Help,
            Some("-V" | "--version") => return Action::Version,
            Some("--debug") => debug = true,
            // Not in the help: only OpenPresenter itself uses it.
            Some(crate::opening::restart::RESTARTED) => restarted = true,
            Some(text) if text.starts_with('-') => return Action::Unknown(text.to_string()),
            _ => files.push(PathBuf::from(argument)),
        }
    }
    Action::Run {
        debug,
        restarted,
        files,
    }
}
