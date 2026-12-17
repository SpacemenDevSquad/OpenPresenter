//! Keys as the system and Slint write them.

use crate::commands::list::COMMANDS;
use crate::commands::{KEYS, PRESSED};
use global_hotkey::hotkey::HotKey;

/// Uses `keys` (one per command, in the order of [`COMMANDS`]) from now on.
pub fn set_keys(keys: Vec<Option<HotKey>>) {
    KEYS.with(|current| *current.borrow_mut() = keys);
}

/// A key was pressed (from the winit hook): notes which commands it is,
/// for the key handlers Slint is about to run.
pub fn note_pressed(hotkey: Option<HotKey>) {
    let ids = hotkey.map_or_else(Vec::new, |hotkey| {
        KEYS.with(|keys| {
            keys.borrow()
                .iter()
                .zip(COMMANDS)
                .filter(|(key, _)| **key == Some(hotkey))
                .map(|(_, command)| command.id)
                .collect()
        })
    });
    PRESSED.with(|pressed| *pressed.borrow_mut() = ids);
}

/// True if the key being pressed is command `id`'s (`Commands.pressed`).
pub fn pressed(id: &str) -> bool {
    PRESSED.with(|pressed| pressed.borrow().contains(&id))
}

/// `hotkey` as a Slint menu shortcut: Slint's `Control` is ⌘ on a Mac and
/// Ctrl elsewhere, its `Meta` ⌃ on a Mac and the Windows key elsewhere.
/// The empty shortcut (none) if Slint has no name for its key.
pub fn menu_keys(hotkey: Option<HotKey>) -> slint::Keys {
    use global_hotkey::hotkey::Modifiers;
    let Some(hotkey) = hotkey else {
        return slint::Keys::default();
    };
    let Some(key) = slint_key(hotkey.key) else {
        return slint::Keys::default();
    };
    let (command, control) = if cfg!(target_os = "macos") {
        ("Control", "Meta")
    } else {
        ("Meta", "Control")
    };
    let mut parts: Vec<&str> = Vec::new();
    if hotkey.mods.contains(Modifiers::META) {
        parts.push(command);
    }
    if hotkey.mods.contains(Modifiers::CONTROL) {
        parts.push(control);
    }
    if hotkey.mods.contains(Modifiers::ALT) {
        parts.push("Alt");
    }
    if hotkey.mods.contains(Modifiers::SHIFT) {
        parts.push("Shift");
    }
    parts.push(&key);
    slint::Keys::from_parts(parts.iter().copied()).unwrap_or_default()
}

/// Slint's name for a key (or the character it types, lowercase), if it
/// has one.
fn slint_key(code: global_hotkey::hotkey::Code) -> Option<String> {
    use global_hotkey::hotkey::Code;
    let name = code.to_string();
    if let Some(letter) = name.strip_prefix("Key") {
        return Some(letter.to_lowercase());
    }
    if let Some(digit) = name.strip_prefix("Digit") {
        return Some(digit.into());
    }
    if name.len() <= 3 && name.starts_with('F') && name[1..].parse::<u8>().is_ok() {
        return Some(name);
    }
    let named = match code {
        Code::ArrowLeft => "LeftArrow",
        Code::ArrowRight => "RightArrow",
        Code::ArrowUp => "UpArrow",
        Code::ArrowDown => "DownArrow",
        Code::Enter | Code::NumpadEnter => "Return",
        Code::Space => "Space",
        Code::Tab => "Tab",
        Code::Backspace => "Backspace",
        Code::Delete => "Delete",
        Code::Escape => "Escape",
        Code::Home => "Home",
        Code::End => "End",
        Code::PageUp => "PageUp",
        Code::PageDown => "PageDown",
        Code::Insert => "Insert",
        Code::Minus => "-",
        Code::Equal => "=",
        Code::BracketLeft => "[",
        Code::BracketRight => "]",
        Code::Backslash => "\\",
        Code::Semicolon => ";",
        Code::Quote => "'",
        Code::Backquote => "`",
        Code::Comma => ",",
        Code::Period => ".",
        Code::Slash => "/",
        _ => return None,
    };
    Some(named.into())
}

#[cfg(test)]
#[path = "../../tests/unit/commands/keys.rs"]
mod tests;
