//! Settings → Hotkeys → Commands (ADR-0015): the key of each of the
//! operator's commands, kept in the settings table. The commands and their
//! defaults are in [`crate::commands`].

use crate::commands::keys::menu_keys;
use crate::commands::list::COMMANDS;
use crate::commands::{Choice, SETTING_PREFIX};
use crate::controller::Controller;
use crate::controller::macros::state::Recording;
use crate::ui::{CommandRow, Commands};
use global_hotkey::hotkey::HotKey;
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// At startup: reads each command's key and uses them.
    pub(crate) fn load_commands(&mut self) {
        let database = self.database();
        self.command_choices = COMMANDS
            .iter()
            .map(|command| {
                let saved = database.and_then(|database| {
                    database
                        .setting(&format!("{SETTING_PREFIX}{}", command.id))
                        .ok()
                        .flatten()
                });
                Choice::from_setting(saved.as_deref())
            })
            .collect();
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Commands>()
                .on_pressed(|id| crate::commands::keys::pressed(&id));
        }
        self.use_commands();
    }

    /// Each command's key now, in the order of [`COMMANDS`].
    fn command_keys(&self) -> Vec<Option<HotKey>> {
        COMMANDS
            .iter()
            .zip(&self.command_choices)
            .map(|(command, choice)| choice.key(command))
            .collect()
    }

    /// Uses the chosen keys: for the key handlers, the menus and Settings.
    fn use_commands(&self) {
        let keys = self.command_keys();
        crate::commands::keys::set_keys(keys.clone());
        if let Some(ui) = self.ui.upgrade() {
            let global = ui.global::<Commands>();
            for (command, key) in COMMANDS.iter().zip(keys) {
                let shortcut = menu_keys(key);
                match command.id {
                    "new" => global.set_new(shortcut),
                    "open" => global.set_open(shortcut),
                    "save" => global.set_save(shortcut),
                    "save-as" => global.set_save_as(shortcut),
                    "import-text" => global.set_import_text(shortcut),
                    "import-deck" => global.set_import_deck(shortcut),
                    "import-propresenter-folder" => global.set_import_propresenter_folder(shortcut),
                    "import-propresenter-songs" => global.set_import_propresenter_songs(shortcut),
                    "import-powerpoint" => global.set_import_powerpoint(shortcut),
                    "import-bible-verses" => global.set_import_bible_verses(shortcut),
                    "import-bundle" => global.set_import_bundle(shortcut),
                    "import-propresenter-playlist" => {
                        global.set_import_propresenter_playlist(shortcut)
                    }
                    "export-bundle" => global.set_export_bundle(shortcut),
                    "import-macro" => global.set_import_macro(shortcut),
                    "tab-show" => global.set_tab_show(shortcut),
                    "tab-edit" => global.set_tab_edit(shortcut),
                    "tab-overlays" => global.set_tab_overlays(shortcut),
                    "tab-macros" => global.set_tab_macros(shortcut),
                    "tab-settings" => global.set_tab_settings(shortcut),
                    "library" => global.set_library(shortcut),
                    "minimize" => global.set_minimize(shortcut),
                    "zoom" => global.set_zoom(shortcut),
                    "full-screen" => global.set_full_screen(shortcut),
                    // Handled by the key handlers, not a menu item.
                    _ => {}
                }
            }
        }
        self.show_commands();
    }

    /// Fills Settings → Hotkeys → Commands.
    pub(crate) fn show_commands(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let keys = self.command_keys();
        let rows: Vec<CommandRow> = COMMANDS
            .iter()
            .enumerate()
            .map(|(index, command)| {
                let key = keys.get(index).copied().flatten();
                let choice = self
                    .command_choices
                    .get(index)
                    .copied()
                    .unwrap_or(Choice::Default);
                let changed = choice.key(command) != command.default_key();
                // A changed key another command has too: say which, in
                // case they apply at the same time.
                let shared: Vec<&str> = match key {
                    Some(key) if changed => COMMANDS
                        .iter()
                        .zip(&keys)
                        .filter(|(other, other_key)| {
                            other.id != command.id && **other_key == Some(key)
                        })
                        .map(|(other, _)| other.name)
                        .collect(),
                    _ => Vec::new(),
                };
                let first_in_group = index == 0 || COMMANDS[index - 1].group != command.group;
                CommandRow {
                    group: if first_in_group { command.group } else { "" }.into(),
                    name: command.name.into(),
                    keys: key.map(crate::hotkeys::label).unwrap_or_default().into(),
                    recording: self.macros.recording == Some(Recording::Command(index)),
                    changed,
                    note: if shared.is_empty() {
                        String::new()
                    } else {
                        format!("Also {}", shared.join(", "))
                    }
                    .into(),
                }
            })
            .collect();
        ui.global::<Commands>()
            .set_rows(ModelRc::new(VecModel::from(rows)));
    }

    /// A command's key field was clicked: the next key pressed becomes its
    /// key. Clicked again while recording, it stops.
    pub fn commands_record(&mut self, index: usize) {
        if index >= COMMANDS.len() {
            return;
        }
        let recording = Recording::Command(index);
        self.record_key((self.macros.recording != Some(recording)).then_some(recording));
    }

    /// A key was recorded for command `index`.
    pub(crate) fn command_recorded(&mut self, index: usize, hotkey: HotKey) {
        self.choose_command_key(index, Choice::Key(hotkey));
    }

    /// Clear: the command has no key.
    pub fn commands_clear(&mut self, index: usize) {
        self.choose_command_key(index, Choice::None);
    }

    /// Default: the command's default key again.
    pub fn commands_reset(&mut self, index: usize) {
        self.choose_command_key(index, Choice::Default);
    }

    /// Saves `choice` for command `index` and uses it.
    fn choose_command_key(&mut self, index: usize, choice: Choice) {
        let (Some(command), Some(current)) =
            (COMMANDS.get(index), self.command_choices.get_mut(index))
        else {
            return;
        };
        // Its default key, chosen again, is the default (it follows the
        // platform's).
        let choice = match choice {
            Choice::Key(key) if Some(key) == command.default_key() => Choice::Default,
            other => other,
        };
        *current = choice;
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(
                &format!("{SETTING_PREFIX}{}", command.id),
                &choice.setting(),
            )
        {
            tracing::warn!(%error, "couldn't save a command's key");
        }
        self.use_commands();
    }
}
