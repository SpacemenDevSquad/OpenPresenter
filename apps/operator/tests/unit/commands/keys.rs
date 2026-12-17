use crate::commands::keys::{menu_keys, note_pressed, pressed, set_keys};
use crate::commands::list::{COMMANDS, Command};
use global_hotkey::hotkey::HotKey;

#[test]
fn pressed_keys_name_every_command_they_are() {
    let keys: Vec<Option<HotKey>> = COMMANDS.iter().map(Command::default_key).collect();
    set_keys(keys);
    // ⌘I (Ctrl+I): Italic while typing, Import Text File… otherwise.
    let italic = COMMANDS
        .iter()
        .find(|command| command.id == "italic")
        .and_then(Command::default_key);
    note_pressed(italic);
    assert!(pressed("italic") && pressed("import-text"));
    assert!(!pressed("bold"));
    note_pressed(None);
    assert!(!pressed("italic"));
}

#[test]
fn every_default_key_can_be_a_menu_shortcut() {
    for command in COMMANDS {
        if let Some(key) = command.default_key() {
            assert_ne!(
                menu_keys(Some(key)),
                slint::Keys::default(),
                "{}",
                command.id
            );
        }
    }
    assert_eq!(menu_keys(None), slint::Keys::default());
}
