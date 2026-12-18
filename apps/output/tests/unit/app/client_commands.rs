use crate::app::client_commands::{command_for_key, same_version};
use protocol::Command;
use winit::keyboard::{Key, NamedKey};

#[test]
fn keys_on_an_output_window_become_commands() {
    let named = |key| command_for_key(Key::Named(key));
    assert_eq!(named(NamedKey::ArrowRight), Some(Command::Next));
    assert_eq!(named(NamedKey::Space), Some(Command::Next));
    assert_eq!(named(NamedKey::PageDown), Some(Command::Next));
    assert_eq!(named(NamedKey::ArrowLeft), Some(Command::Previous));
    assert_eq!(named(NamedKey::PageUp), Some(Command::Previous));
}

#[test]
fn escape_does_not_quit_the_output() {
    // Closing the output is the operator's job.
    assert_eq!(command_for_key(Key::Named(NamedKey::Escape)), None);
}

#[test]
fn clear_and_black_have_no_keys() {
    // The owner decided clear and black belong in macros (later).
    for text in ["c", "C", "b", "B", "."] {
        assert_eq!(command_for_key(Key::Character(text)), None, "{text}");
    }
}

#[test]
fn only_the_same_app_version_is_served() {
    assert!(same_version(crate::VERSION));
    assert!(!same_version("0.0.1"));
    assert!(!same_version(""));
}
