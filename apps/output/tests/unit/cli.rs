use crate::cli::{Action, CliError, parse};
use std::ffi::OsString;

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
    // Slides and displays now come from the operator (ADR-0001).
    assert_eq!(
        parse_strs(&["decks.txt"]),
        Err(CliError::Unknown("decks.txt".into()))
    );
    assert_eq!(
        parse_strs(&["--assign"]),
        Err(CliError::Unknown("--assign".into()))
    );
}
