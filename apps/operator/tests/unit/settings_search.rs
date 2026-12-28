//! Finding a setting by name.

use super::matches;
use crate::commands::list::COMMANDS;

fn names(query: &str) -> Vec<String> {
    matches(query).into_iter().map(|entry| entry.name).collect()
}

#[test]
fn every_word_must_be_found_and_names_come_before_places() {
    let found = names("mirror password");
    assert_eq!(found, ["Require password for new mirrors"]);
    // "Password" alone also finds the Remote Controller's.
    assert!(names("password").contains(&"Require password for new devices".to_string()));
}

#[test]
fn a_name_that_starts_with_the_search_comes_first() {
    let found = names("allow");
    assert!(found[0].starts_with("Allow"), "{found:?}");
    assert!(
        found
            .iter()
            .all(|name| name.to_lowercase().contains("allow"))
    );
}

#[test]
fn a_section_name_finds_its_settings() {
    let found = names("audio");
    assert!(found.contains(&"Audio Output".to_string()));
    assert!(found.contains(&"Audio Monitoring".to_string()));
}

#[test]
fn commands_are_found_by_name() {
    let command = COMMANDS[0].name;
    assert!(names(command).contains(&format!("{command} key")));
}

#[test]
fn nothing_typed_finds_nothing() {
    assert!(matches("   ").is_empty());
    assert!(matches("no such setting anywhere").is_empty());
}
