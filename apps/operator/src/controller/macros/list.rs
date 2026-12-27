//! The list of macros.

use crate::controller::Controller;
use crate::controller::library::dialogs::Pending;
use crate::controller::macros::state::{Dialog, Entry};
use crate::ui::{MacroEntry, Macros};
use database::MacroId;
use macros::canvas::Canvas;
use model::{Macro, MacroSymbol};
use slint::{ComponentHandle, ModelRc, VecModel};

/// A new macro's name.
const NEW_NAME: &str = "Untitled Macro";

impl Controller {
    /// At startup: reads the macros (the Show tab shows the pinned ones)
    /// and how pinned macros are shown.
    pub(crate) fn load_macros(&mut self) {
        self.macros.list = self
            .database()
            .map(|database| match database.macros() {
                Ok(macros) => macros
                    .into_iter()
                    .map(|(id, found)| Entry {
                        id,
                        name: found.name,
                        symbol: found.symbol,
                        pinned: found.pinned,
                        hotkey: found.hotkey,
                    })
                    .collect(),
                Err(error) => {
                    tracing::warn!(%error, "couldn't read the macros");
                    Vec::new()
                }
            })
            .unwrap_or_default();
        self.show_macro_list();
        self.register_hotkeys();
    }

    /// The Macros tab opened: the first macro opens the first time.
    pub fn macros_shown(&mut self) {
        if !self.macros.opened {
            self.macros.opened = true;
            let first = self.macros.list.first().map(|entry| entry.id);
            self.open_macro(first);
        }
        self.show_macro_choices();
        self.show_macro_list();
        self.show_macro_canvas();
    }

    /// The + above the macro list: asks for the new macro's name and
    /// symbol.
    pub fn macros_add(&mut self) {
        let name = self.free_macro_name(NEW_NAME);
        self.open_macro_dialog(
            Dialog::New,
            "New Macro",
            &name,
            MacroSymbol::default(),
            "Create",
        );
    }

    /// Right-click → Change Symbol…: the dialog, for this macro.
    pub fn macros_change_symbol(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index).cloned() else {
            return;
        };
        self.open_macro_dialog(
            Dialog::Edit(entry.id),
            "Change Symbol",
            &entry.name,
            entry.symbol,
            "Done",
        );
    }

    fn open_macro_dialog(
        &mut self,
        dialog: Dialog,
        title: &str,
        name: &str,
        symbol: MacroSymbol,
        button: &str,
    ) {
        self.macros.dialog = Some(dialog);
        if let Some(ui) = self.ui.upgrade() {
            let macros = ui.global::<Macros>();
            macros.set_dialog_title(title.into());
            macros.set_dialog_name(name.into());
            macros.set_dialog_symbol(symbol.index() as i32);
            macros.set_dialog_button(button.into());
            macros.set_dialog_open(true);
        }
    }

    /// The dialog's Create (or Done): a new macro with this name and
    /// symbol, opened; or the edited macro's new name and symbol. An empty
    /// name keeps the old one (or the usual new name).
    pub fn macros_dialog_done(&mut self, name: &str, symbol: i32) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Macros>().set_dialog_open(false);
        }
        let symbol = MacroSymbol::from_index(usize::try_from(symbol).unwrap_or_default());
        let name = name.trim();
        match self.macros.dialog.take() {
            Some(Dialog::New) => {
                let name = if name.is_empty() {
                    self.free_macro_name(NEW_NAME)
                } else {
                    name.to_string()
                };
                self.add_macro(Macro {
                    name,
                    symbol,
                    ..Macro::default()
                });
            }
            Some(Dialog::Edit(id)) => self.change_macro(id, |found| {
                if !name.is_empty() {
                    found.name = name.to_string();
                }
                found.symbol = symbol;
            }),
            None => {}
        }
    }

    /// The dialog's Cancel.
    pub fn macros_dialog_cancel(&mut self) {
        self.macros.dialog = None;
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Macros>().set_dialog_open(false);
        }
    }

    /// Right-click → Pin (or Unpin): the macro shows in the Show tab's
    /// Macros area (or not).
    pub fn macros_toggle_pin(&mut self, index: usize) {
        if let Some(entry) = self.macros.list.get(index) {
            let pinned = !entry.pinned;
            self.change_macro(entry.id, |found| found.pinned = pinned);
        }
    }

    /// A macro of the list was clicked: it is shown on the canvas.
    pub fn macros_select(&mut self, index: usize) {
        let id = self.macros.list.get(index).map(|entry| entry.id);
        if id.is_some() && id != self.macros.selected {
            self.open_macro(id);
        }
        self.show_macro_list();
    }

    /// A macro was renamed (in place). An empty name keeps the old one.
    pub fn macros_rename(&mut self, index: usize, name: &str) {
        let name = name.trim().to_string();
        match self.macros.list.get(index) {
            Some(entry) if !name.is_empty() && name != entry.name => {
                self.change_macro(entry.id, |found| found.name = name);
            }
            _ => self.show_macro_list(),
        }
    }

    /// Right-click → Duplicate: a copy named `Name [1]`, opened (not
    /// pinned).
    pub fn macros_duplicate(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index).cloned() else {
            return;
        };
        let Some(mut copy) = self.read_macro(entry.id) else {
            return;
        };
        copy.name = self.free_macro_name(&entry.name);
        copy.pinned = false;
        // A hotkey runs one macro.
        copy.hotkey = None;
        self.add_macro(copy);
    }

    /// Right-click → Delete: asks first (macros have no undo).
    pub fn macros_delete(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index).cloned() else {
            return;
        };
        self.open_confirm_dialog(
            &format!("Delete “{}”?", entry.name),
            "This can't be undone.",
            "Delete",
            Pending::DeleteMacro(entry.id),
        );
    }

    /// "Delete" was confirmed: the macro is deleted, and the next one (or
    /// the one before) is opened.
    pub(crate) fn delete_macro(&mut self, id: MacroId) {
        if let Some(database) = self.database()
            && let Err(error) = database.delete_macro(id)
        {
            crate::controller::window::show_error("Couldn't delete the macro", &error.to_string());
            return;
        }
        let list = &mut self.macros.list;
        let Some(index) = list.iter().position(|entry| entry.id == id) else {
            return;
        };
        list.remove(index);
        // Its hotkey is free again.
        self.register_hotkeys();
        let list = &mut self.macros.list;
        if self.macros.selected == Some(id) {
            let next = list
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|before| list.get(before)))
                .map(|entry| entry.id);
            self.open_macro(next);
        }
        self.show_macro_list();
    }

    /// `wanted`, or `wanted [1]` (and so on) if a macro has that name.
    pub(crate) fn free_macro_name(&self, wanted: &str) -> String {
        let taken = |name: &str| self.macros.list.iter().any(|entry| entry.name == name);
        if taken(wanted) {
            model::duplicate_title(wanted, taken)
        } else {
            wanted.to_string()
        }
    }

    /// Stores `added` at the end of the list and opens it.
    pub(crate) fn add_macro(&mut self, added: Macro) {
        let Some(database) = self.database() else {
            return;
        };
        match database.add_macro(&added) {
            Ok(id) => {
                self.macros.list.push(Entry {
                    id,
                    name: added.name,
                    symbol: added.symbol,
                    pinned: added.pinned,
                    hotkey: added.hotkey,
                });
                self.open_macro(Some(id));
                self.show_macro_list();
            }
            Err(error) => {
                crate::controller::window::show_error("Couldn't add the macro", &error.to_string())
            }
        }
    }

    /// Changes macro `id` with `change` (its name, symbol or pin), saves
    /// it, and shows the list again.
    pub(crate) fn change_macro(&mut self, id: MacroId, change: impl FnOnce(&mut Macro)) {
        if let Some(mut found) = self.read_macro(id) {
            change(&mut found);
            self.write_macro(id, &found);
            if let Some(entry) = self.macros.list.iter_mut().find(|entry| entry.id == id) {
                entry.name = found.name;
                entry.symbol = found.symbol;
                entry.pinned = found.pinned;
                entry.hotkey = found.hotkey;
            }
        }
        self.show_macro_list();
    }

    pub(crate) fn read_macro(&self, id: MacroId) -> Option<Macro> {
        let database = self.database()?;
        match database.macros() {
            Ok(macros) => macros
                .into_iter()
                .find(|(found, _)| *found == id)
                .map(|(_, found)| found),
            Err(error) => {
                tracing::warn!(%error, "couldn't read a macro");
                None
            }
        }
    }

    pub(crate) fn write_macro(&self, id: MacroId, saved: &Macro) {
        if let Some(database) = self.database()
            && let Err(error) = database.save_macro(id, saved)
        {
            crate::controller::window::show_error("Couldn't save the macro", &error.to_string());
        }
    }

    /// Shows macro `id` on the canvas (an empty canvas with `None`), and
    /// centers the view on its blocks.
    fn open_macro(&mut self, id: Option<MacroId>) {
        self.macros.selected = id;
        let stacks = id
            .and_then(|id| self.read_macro(id))
            .map(|found| found.stacks)
            .unwrap_or_default();
        // Its undo history starts here the first time it opens.
        if let Some(id) = id {
            self.macros.histories.entry(id).or_insert_with(|| {
                let mut history = crate::controller::history::History::default();
                history.reset(stacks.clone());
                history
            });
        }
        let widths = std::mem::take(&mut self.macros.canvas.widths);
        self.macros.canvas = Canvas::from_stacks(&stacks, widths);
        // New block ids: the rows start again.
        self.macros.rows.set_vec(Vec::new());
        self.show_macro_canvas();
        if let Some(ui) = self.ui.upgrade() {
            let macros = ui.global::<Macros>();
            macros.set_center_serial(macros.get_center_serial().wrapping_add(1));
        }
    }

    /// Shows the macro list (which one is open), and the pinned macros in
    /// the Show tab.
    pub(crate) fn show_macro_list(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let macros = ui.global::<Macros>();
        // Lit while a run from its pinned button goes.
        let running = |id: MacroId| {
            self.macros
                .running
                .iter()
                .any(|run| run.macro_id == id && run.from_pin)
        };
        let row = |entry: &Entry| MacroEntry {
            name: entry.name.as_str().into(),
            symbol: entry.symbol.index() as i32,
            pinned: entry.pinned,
            running: running(entry.id),
        };
        let entries: Vec<MacroEntry> = self.macros.list.iter().map(row).collect();
        let pinned: Vec<MacroEntry> = self
            .macros
            .list
            .iter()
            .filter(|entry| entry.pinned)
            .map(row)
            .collect();
        let selected = self
            .macros
            .list
            .iter()
            .position(|entry| Some(entry.id) == self.macros.selected)
            .map_or(-1, |index| index as i32);
        macros.set_entries(ModelRc::new(VecModel::from(entries)));
        // A mirror shows its master's (ADR-0024).
        if !self.is_mirror() {
            macros.set_pinned(ModelRc::new(VecModel::from(pinned)));
        }
        macros.set_selected(selected);
        macros.set_has_macro(self.macros.selected.is_some());
        self.show_hotkeys();
        self.send_controls();
    }
}
