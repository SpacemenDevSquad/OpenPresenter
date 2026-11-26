//! The operator's commands and their keys (ADR-0075): Settings → Hotkeys →
//! Commands.
//!
//! Every key the operator reacts to, apart from typing and dialog keys
//! (arrows, Home/End and Esc while typing; Return and Esc in fields and
//! dialogs), is a command in [`COMMANDS`], with a default on macOS and
//! another on Windows and Linux. The user can give any command another key,
//! or none; menu items without a default key are listed too, to be given
//! one.
//!
//! Keys are matched by the key physically pressed, like macro hotkeys
//! ([`crate::hotkeys`], ADR-0074), so ⌥ combinations work on a Mac: the
//! winit hook notes which commands the pressed key is ([`note_pressed`])
//! just before Slint handles the same key, and the Slint key handlers ask
//! `Commands.pressed("undo")` instead of looking at the typed text. Menu
//! items show their command's key as their shortcut and handle it
//! themselves ([`menu_keys`]).
//!
//! Commands only work in OpenPresenter: Copy in every app would break the
//! others. Several commands may share a key when they never apply at the
//! same time (Italic while typing, Import Text File… otherwise).

use global_hotkey::hotkey::HotKey;
use std::cell::RefCell;

/// One command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// What it is saved and asked for by (`Commands.pressed("undo")`).
    pub id: &'static str,
    /// What Settings → Hotkeys calls it.
    pub name: &'static str,
    /// The heading it is listed under.
    pub group: &'static str,
    /// Its key on macOS (`global-hotkey` text: `meta` is ⌘, `control` ⌃);
    /// `None` for none.
    pub mac: Option<&'static str>,
    /// Its key on Windows and Linux (`control` is Ctrl, `meta` the
    /// Windows key).
    pub other: Option<&'static str>,
}

impl Command {
    /// Its default key on this computer.
    pub fn default_key(&self) -> Option<HotKey> {
        let text = if cfg!(target_os = "macos") {
            self.mac
        } else {
            self.other
        };
        text.and_then(crate::hotkeys::parse)
    }
}

const fn command(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    mac: Option<&'static str>,
    other: Option<&'static str>,
) -> Command {
    Command {
        id,
        name,
        group,
        mac,
        other,
    }
}

/// The same key on every platform, with ⌘ on a Mac where Windows and
/// Linux have Ctrl: `both("KeyS")` is ⌘S and Ctrl+S.
macro_rules! command_key {
    ($id:literal, $name:literal, $group:literal, $key:literal) => {
        command(
            $id,
            $name,
            $group,
            Some(concat!("meta+", $key)),
            Some(concat!("control+", $key)),
        )
    };
}

/// Every command, in the order Settings → Hotkeys lists them.
pub const COMMANDS: &[Command] = &[
    command_key!("new", "New", "File", "KeyN"),
    command_key!("open", "Open…", "File", "KeyO"),
    command_key!("save", "Save", "File", "KeyS"),
    command(
        "save-as",
        "Save As…",
        "File",
        Some("shift+meta+KeyS"),
        Some("shift+control+KeyS"),
    ),
    command_key!("import-text", "Import Text File…", "File", "KeyI"),
    command(
        "import-deck",
        "Import OpenPresenter Deck…",
        "File",
        None,
        None,
    ),
    command(
        "import-propresenter-folder",
        "Import ProPresenter Library Folder…",
        "File",
        None,
        None,
    ),
    command(
        "import-propresenter-songs",
        "Import ProPresenter Songs…",
        "File",
        None,
        None,
    ),
    command(
        "import-powerpoint",
        "Import PowerPoint…",
        "File",
        None,
        None,
    ),
    command(
        "import-bundle",
        "Import OpenPresenter Bundle…",
        "File",
        None,
        None,
    ),
    command(
        "import-propresenter-playlist",
        "Import ProPresenter Playlist…",
        "File",
        None,
        None,
    ),
    command(
        "export-bundle",
        "Export OpenPresenter Bundle…",
        "File",
        None,
        None,
    ),
    command_key!("undo", "Undo", "Edit", "KeyZ"),
    command(
        "redo",
        "Redo",
        "Edit",
        Some("shift+meta+KeyZ"),
        Some("control+KeyY"),
    ),
    command_key!("cut", "Cut", "Edit", "KeyX"),
    command_key!("copy", "Copy", "Edit", "KeyC"),
    command_key!("paste", "Paste", "Edit", "KeyV"),
    command_key!("duplicate", "Duplicate", "Edit", "KeyD"),
    command_key!("select-all", "Select All", "Edit", "KeyA"),
    // ⌘Delete on a Mac (whose Delete key is Backspace), the Delete key
    // elsewhere: a stray Backspace deletes nothing.
    command(
        "delete",
        "Delete",
        "Edit",
        Some("meta+Backspace"),
        Some("Delete"),
    ),
    command_key!("tab-show", "Show Tab", "View", "Digit1"),
    command_key!("tab-edit", "Edit Tab", "View", "Digit2"),
    command_key!("tab-overlays", "Overlays Tab", "View", "Digit3"),
    command_key!("tab-macros", "Macros Tab", "View", "Digit4"),
    command_key!("tab-settings", "Settings Tab", "View", "Digit5"),
    command_key!("library", "Show or Hide Library", "View", "KeyL"),
    command_key!("minimize", "Minimize", "Window", "KeyM"),
    command("zoom", "Zoom", "Window", None, None),
    command(
        "full-screen",
        "Full Screen",
        "Window",
        Some("control+meta+KeyF"),
        Some("control+meta+KeyF"),
    ),
    command(
        "next-slide",
        "Next Slide",
        "Show",
        Some("ArrowRight"),
        Some("ArrowRight"),
    ),
    // Presentation clickers send Page Down and Page Up.
    command(
        "next-slide-clicker",
        "Next Slide (Clicker)",
        "Show",
        Some("PageDown"),
        Some("PageDown"),
    ),
    command(
        "next-slide-space",
        "Next Slide (Space Bar)",
        "Show",
        Some("Space"),
        Some("Space"),
    ),
    command(
        "previous-slide",
        "Previous Slide",
        "Show",
        Some("ArrowLeft"),
        Some("ArrowLeft"),
    ),
    command(
        "previous-slide-clicker",
        "Previous Slide (Clicker)",
        "Show",
        Some("PageUp"),
        Some("PageUp"),
    ),
    command(
        "nudge-left",
        "Move Left",
        "Editor",
        Some("ArrowLeft"),
        Some("ArrowLeft"),
    ),
    command(
        "nudge-right",
        "Move Right",
        "Editor",
        Some("ArrowRight"),
        Some("ArrowRight"),
    ),
    command(
        "nudge-up",
        "Move Up",
        "Editor",
        Some("ArrowUp"),
        Some("ArrowUp"),
    ),
    command(
        "nudge-down",
        "Move Down",
        "Editor",
        Some("ArrowDown"),
        Some("ArrowDown"),
    ),
    command_key!("bold", "Bold", "Text", "KeyB"),
    command_key!("italic", "Italic", "Text", "KeyI"),
    command_key!("underline", "Underline", "Text", "KeyU"),
    command_key!("slide-break", "Insert Slide Break", "Reflow", "Enter"),
];

/// Settings key prefix: `hotkeys.command.<id>` holds a command's key as
/// `global-hotkey` text, `none` for none, or `default` (or nothing) for
/// its default.
pub const SETTING_PREFIX: &str = "hotkeys.command.";

/// A saved choice of key for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Its default key.
    Default,
    /// No key.
    None,
    /// This key.
    Key(HotKey),
}

impl Choice {
    /// From its saved text (anything unreadable is the default).
    pub fn from_setting(text: Option<&str>) -> Self {
        match text {
            None | Some("default") | Some("") => Self::Default,
            Some("none") => Self::None,
            Some(text) => crate::hotkeys::parse(text).map_or(Self::Default, Self::Key),
        }
    }

    /// As saved.
    pub fn setting(&self) -> String {
        match self {
            Self::Default => "default".into(),
            Self::None => "none".into(),
            Self::Key(hotkey) => crate::hotkeys::text(*hotkey),
        }
    }

    /// The key it gives `command`.
    pub fn key(&self, command: &Command) -> Option<HotKey> {
        match self {
            Self::Default => command.default_key(),
            Self::None => None,
            Self::Key(hotkey) => Some(*hotkey),
        }
    }
}

thread_local! {
    /// Each command's key now, in the order of [`COMMANDS`].
    static KEYS: RefCell<Vec<Option<HotKey>>> =
        RefCell::new(COMMANDS.iter().map(Command::default_key).collect());
    /// The commands the key being pressed now is.
    static PRESSED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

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
mod tests {
    use super::*;

    #[test]
    fn every_command_has_a_unique_id_and_readable_defaults() {
        for (index, command) in COMMANDS.iter().enumerate() {
            assert!(
                COMMANDS[..index].iter().all(|other| other.id != command.id),
                "{} twice",
                command.id
            );
            for text in [command.mac, command.other].into_iter().flatten() {
                assert!(
                    crate::hotkeys::parse(text).is_some(),
                    "{}: {text}",
                    command.id
                );
            }
        }
    }

    #[test]
    fn choices_are_saved_and_read_back() {
        let undo = COMMANDS
            .iter()
            .find(|command| command.id == "undo")
            .expect("undo");
        assert_eq!(Choice::from_setting(None), Choice::Default);
        assert_eq!(Choice::from_setting(Some("none")).key(undo), None);
        let f1 = crate::hotkeys::parse("F1").expect("F1");
        let choice = Choice::Key(f1);
        assert_eq!(Choice::from_setting(Some(&choice.setting())), choice);
        assert_eq!(choice.key(undo), Some(f1));
        assert_eq!(Choice::Default.key(undo), undo.default_key());
        assert_eq!(Choice::from_setting(Some("garbage")), Choice::Default);
    }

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
}
