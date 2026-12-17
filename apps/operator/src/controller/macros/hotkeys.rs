//! Settings → Hotkeys (ADR-0015): a hotkey for each macro, which runs it
//! even while another app is in front. The keys themselves are handled by
//! [`crate::hotkeys`].

use super::super::Controller;
use crate::controller::macros::state::Recording;
use crate::ui::{HotkeyRow, Macros};
use database::MacroId;
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// Takes every macro's hotkey (at startup, and after any change), and
    /// notes the ones another app has.
    pub(crate) fn register_hotkeys(&mut self) {
        let hotkeys = self
            .macros
            .list
            .iter()
            .filter_map(|entry| {
                let hotkey = crate::hotkeys::parse(entry.hotkey.as_deref()?)?;
                Some((hotkey, entry.id))
            })
            .collect();
        self.macros.refused = crate::hotkeys::set(hotkeys);
        self.show_hotkeys();
    }

    /// Fills Settings → Hotkeys: every macro, its hotkey, and a warning
    /// where one is needed.
    pub(crate) fn show_hotkeys(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows: Vec<HotkeyRow> = self
            .macros
            .list
            .iter()
            .map(|entry| {
                let hotkey = entry.hotkey.as_deref().and_then(crate::hotkeys::parse);
                let note = if self.macros.refused.contains(&entry.id) {
                    "Used by another app"
                } else if hotkey.is_some_and(crate::hotkeys::is_bare) {
                    "Blocks this key in other apps"
                } else {
                    ""
                };
                HotkeyRow {
                    name: entry.name.as_str().into(),
                    symbol: entry.symbol.index() as i32,
                    keys: hotkey.map(crate::hotkeys::label).unwrap_or_default().into(),
                    recording: self.macros.recording == Some(Recording::Macro(entry.id)),
                    note: note.into(),
                }
            })
            .collect();
        ui.global::<Macros>()
            .set_hotkeys(ModelRc::new(VecModel::from(rows)));
    }

    /// A key field was clicked: the next key pressed becomes that macro's
    /// hotkey. Clicked again while recording, it stops.
    pub fn macros_record_hotkey(&mut self, index: usize) {
        let Some(id) = self.macros.list.get(index).map(|entry| entry.id) else {
            return;
        };
        let recording = Recording::Macro(id);
        self.record_key((self.macros.recording != Some(recording)).then_some(recording));
    }

    /// Another tab or Settings page was opened: recording stops, the key
    /// unchanged.
    pub fn macros_stop_recording(&mut self) {
        if self.macros.recording.is_some() {
            self.record_key(None);
        }
    }

    /// Records the next key pressed for `recording` (or stops recording).
    pub(crate) fn record_key(&mut self, recording: Option<Recording>) {
        self.macros.recording = recording;
        crate::hotkeys::record(recording.is_some());
        self.show_hotkeys();
        self.show_commands();
    }

    /// A key was pressed while recording: it becomes the macro's hotkey
    /// (taken from any other macro that had it); `None` (Esc) keeps the
    /// one it had.
    pub fn hotkey_recorded(&mut self, hotkey: Option<global_hotkey::hotkey::HotKey>) {
        let Some(recording) = self.macros.recording else {
            return;
        };
        self.record_key(None);
        let id = match recording {
            Recording::Macro(id) => id,
            Recording::Command(index) => {
                if let Some(hotkey) = hotkey {
                    self.command_recorded(index, hotkey);
                }
                return;
            }
        };
        if let Some(hotkey) = hotkey {
            let text = crate::hotkeys::text(hotkey);
            let others: Vec<MacroId> = self
                .macros
                .list
                .iter()
                .filter(|entry| entry.id != id && entry.hotkey.as_deref() == Some(text.as_str()))
                .map(|entry| entry.id)
                .collect();
            for other in others {
                self.change_macro(other, |found| found.hotkey = None);
            }
            self.change_macro(id, |found| found.hotkey = Some(text));
        }
        self.register_hotkeys();
    }

    /// Clear: the macro has no hotkey.
    pub fn macros_clear_hotkey(&mut self, index: usize) {
        let Some(id) = self.macros.list.get(index).map(|entry| entry.id) else {
            return;
        };
        self.change_macro(id, |found| found.hotkey = None);
        self.register_hotkeys();
    }

    /// Macro `id`'s hotkey was pressed: it runs as from its pinned button
    /// (lit if pinned, and not started twice by a key held or pressed
    /// again while it runs).
    pub fn hotkey_pressed(&mut self, id: MacroId) {
        if self
            .macros
            .running
            .iter()
            .any(|run| run.macro_id == id && run.from_pin)
        {
            return;
        }
        tracing::info!(macro_id = id, "hotkey pressed");
        self.start_run(id, true, None);
    }
}
