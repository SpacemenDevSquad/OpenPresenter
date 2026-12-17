//! The operator's commands and their keys (ADR-0015): Settings → Hotkeys →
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
//! ([`crate::hotkeys`], ADR-0015), so ⌥ combinations work on a Mac: the
//! winit hook notes which commands the pressed key is ([`note_pressed`](crate::commands::keys::note_pressed))
//! just before Slint handles the same key, and the Slint key handlers ask
//! `Commands.pressed("undo")` instead of looking at the typed text. Menu
//! items show their command's key as their shortcut and handle it
//! themselves ([`menu_keys`](crate::commands::keys::menu_keys)).
//!
//! Commands only work in OpenPresenter: Copy in every app would break the
//! others. Several commands may share a key when they never apply at the
//! same time (Italic while typing, Import Text File… otherwise).

pub(crate) mod keys;
pub(crate) mod list;

use crate::commands::list::{COMMANDS, Command};
use global_hotkey::hotkey::HotKey;
use std::cell::RefCell;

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

#[cfg(test)]
#[path = "../../tests/unit/commands.rs"]
mod tests;
