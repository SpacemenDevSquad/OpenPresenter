//! Every command, with its usual keys.

use global_hotkey::hotkey::HotKey;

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

pub(crate) const fn command(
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
        "import-bible-verses",
        "Import Bible Verses…",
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
    command("import-macro", "Import Macro…", "File", None, None),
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
    command_key!("tab-show", "Show", "View", "Digit1"),
    command_key!("tab-edit", "Edit", "View", "Digit2"),
    command_key!("tab-overlays", "Overlays", "View", "Digit3"),
    command_key!("tab-macros", "Macros", "View", "Digit4"),
    command_key!("tab-settings", "Settings", "View", "Digit5"),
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

#[cfg(test)]
#[path = "../../tests/unit/commands/list.rs"]
mod tests;
