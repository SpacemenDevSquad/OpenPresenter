//! The display edit dialog (Settings → Displays → Edit): the display's
//! name and screen, and how it is split into outputs, each with its own
//! name and screen, or turned off (ADR-0003).
//!
//! Nothing is kept until Save: the dialog's outputs live here meanwhile,
//! so a column removed and added back has its names and screens again.

use crate::controller::Controller;
use crate::controller::output::splits::output_name;
use crate::controller::window::show_error;
use crate::ui::{self, EditOutput};
use model::DisplaySplit;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::collections::HashMap;

/// The display being edited.
pub(crate) struct DisplayEdit {
    label: String,
    split: DisplaySplit,
    /// Each output's name (`None`: the default one) and screen (an index
    /// into the screen names, 0 Default), by (column, row).
    outputs: HashMap<(u8, u8), (Option<String>, i32)>,
    /// The outputs chosen in the picture (at least one), and the one a
    /// Shift-click counts from.
    selected: Vec<(u8, u8)>,
    anchor: (u8, u8),
    /// The screen (-1 if they differ) and On the fields showed for them, so
    /// only what was changed is given to them all.
    shown_screen: i32,
    shown_on: bool,
}

/// How an output in the picture was clicked.
#[derive(Debug, Clone, Copy, Default)]
struct Click {
    /// Shift: the outputs from the anchor to this one.
    range: bool,
    /// ⌘ (Ctrl elsewhere): add this one, or take it out.
    toggle: bool,
}

/// The outputs chosen after `clicked` was clicked, and the new anchor.
/// A range runs in reading order; at least one output stays chosen.
fn choose_outputs(
    split: &DisplaySplit,
    selected: &[(u8, u8)],
    anchor: (u8, u8),
    clicked: (u8, u8),
    click: Click,
) -> (Vec<(u8, u8)>, (u8, u8)) {
    let parts: Vec<(u8, u8)> = split.parts().collect();
    let index_of = |part: (u8, u8)| parts.iter().position(|other| *other == part);
    if click.range
        && let (Some(from), Some(to)) = (index_of(anchor), index_of(clicked))
    {
        let range = parts[from.min(to)..=from.max(to)].to_vec();
        return (range, anchor);
    }
    if click.toggle {
        let mut chosen = selected.to_vec();
        if let Some(index) = chosen.iter().position(|part| *part == clicked) {
            if chosen.len() > 1 {
                chosen.remove(index);
            }
        } else {
            chosen.push(clicked);
        }
        return (chosen, clicked);
    }
    (vec![clicked], clicked)
}

/// A change to how the display is split, from the dialog's buttons.
#[derive(Debug, Clone, Copy)]
pub enum SplitChange {
    /// "Split horizontally": one more column.
    AddColumn,
    /// "Split vertically": one more row.
    AddRow,
    RemoveColumn,
    RemoveRow,
}

impl Controller {
    /// A display's Edit button, after the dialog has its name and screen:
    /// fills in its outputs.
    pub fn open_display_edit(&mut self, label: &str) {
        let split = self.split_of(label);
        let (screens, chosen) = self.display_screens();
        let screen_of = |label: &str| {
            chosen
                .get(label)
                .and_then(|id| screens.iter().position(|(screen, _)| screen == id))
                .map_or(0, |index| index as i32 + 1)
        };
        let outputs = split
            .parts()
            .filter(|_| split.is_split())
            .map(|part| {
                let part_label = split.part_label(label, part);
                let name = self.saved_display_name(&part_label);
                (part, (name, screen_of(&part_label)))
            })
            .collect();
        self.display_edit = Some(DisplayEdit {
            label: label.to_string(),
            split,
            outputs,
            selected: vec![(0, 0)],
            anchor: (0, 0),
            shown_screen: 0,
            shown_on: true,
        });
        self.show_display_edit();
    }

    /// An output in the dialog's picture was clicked: with Shift, the
    /// outputs from the last one clicked to it; with ⌘ (Ctrl elsewhere),
    /// it is added to the chosen ones or taken out.
    pub fn select_edit_output(&mut self, index: usize, range: bool, toggle: bool) {
        self.keep_edit_output();
        if let Some(edit) = &mut self.display_edit
            && let Some(part) = edit.split.parts().nth(index)
        {
            let click = Click { range, toggle };
            (edit.selected, edit.anchor) =
                choose_outputs(&edit.split, &edit.selected, edit.anchor, part, click);
        }
        self.show_display_edit();
    }

    /// The selected output was turned on or off.
    pub fn edit_output_toggled(&mut self) {
        self.keep_edit_output();
        self.show_display_edit();
    }

    /// One of the split buttons.
    pub fn change_edit_split(&mut self, change: SplitChange) {
        self.keep_edit_output();
        if let Some(edit) = &mut self.display_edit {
            let split = &mut edit.split;
            match change {
                SplitChange::AddColumn => split.add_column(),
                SplitChange::AddRow => split.add_row(),
                SplitChange::RemoveColumn => split.remove_column(),
                SplitChange::RemoveRow => split.remove_row(),
            };
            let parts: Vec<(u8, u8)> = split.parts().collect();
            edit.selected.retain(|part| parts.contains(part));
            if edit.selected.is_empty() {
                edit.selected = vec![(0, 0)];
            }
            if !parts.contains(&edit.anchor) {
                edit.anchor = edit.selected[0];
            }
        }
        self.show_display_edit();
    }

    /// The edit dialog's Save: the display's name, how it is split, and
    /// each output's name and screen (or the display's screen, unsplit).
    pub fn save_display_edit(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.keep_edit_output();
        let displays = ui.global::<ui::Displays>();
        let label = displays.get_edit_label().to_string();
        displays.set_edit_label("".into());
        let Some(edit) = self.display_edit.take().filter(|edit| edit.label == label) else {
            return;
        };
        let old = self.split_of(&label);
        let new = edit.split.clone();
        let part_labels = |split: &DisplaySplit| -> Vec<String> {
            split
                .parts()
                .filter(|_| split.is_split())
                .map(|part| split.part_label(&label, part))
                .collect()
        };
        let kept = part_labels(&new);
        // Outputs that are gone take their names and screens with them.
        for gone in part_labels(&old).iter().filter(|gone| !kept.contains(gone)) {
            self.store_display_name(gone, None);
            self.store_screen(gone, 0);
        }
        if new.is_split() {
            self.store_screen(&label, 0);
            for part in new.parts() {
                let (name, screen) = edit.outputs.get(&part).cloned().unwrap_or_default();
                let part_label = new.part_label(&label, part);
                self.store_display_name(&part_label, name);
                self.store_screen(&part_label, screen);
            }
        } else {
            self.store_screen(&label, displays.get_edit_screen().max(0));
        }
        if new != old && !self.save_split(&label, &new) {
            return;
        }
        // Renaming shows the new names everywhere displays are.
        self.apply_display_rename(&label, &displays.get_edit_name());
        self.send_screens();
    }

    /// Keeps what the dialog's fields say about the chosen outputs: the
    /// name of one alone, and a screen or On changed for them all.
    fn keep_edit_output(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let displays = ui.global::<ui::Displays>();
        let Some(edit) = &self.display_edit else {
            return;
        };
        if !edit.split.is_split() {
            return;
        }
        let name = match edit.selected.as_slice() {
            [part] => {
                let typed = displays.get_edit_output_name().trim().to_string();
                let default = self.default_output_name(&edit.label, &edit.split, *part);
                Some((
                    *part,
                    (!typed.is_empty() && typed != default).then_some(typed),
                ))
            }
            _ => None,
        };
        let screen = displays.get_edit_output_screen();
        let on = displays.get_edit_output_on();
        let Some(edit) = &mut self.display_edit else {
            return;
        };
        if let Some((part, name)) = name {
            edit.outputs.entry(part).or_default().0 = name;
        }
        for part in edit.selected.clone() {
            if screen >= 0 && screen != edit.shown_screen {
                edit.outputs.entry(part).or_default().1 = screen;
            }
            if on != edit.shown_on {
                edit.split.set_on(part, on);
            }
        }
    }

    /// Shows the dialog's outputs: the picture, the buttons and the
    /// chosen outputs' fields.
    fn show_display_edit(&mut self) {
        let (Some(ui), Some(edit)) = (self.ui.upgrade(), &self.display_edit) else {
            return;
        };
        let displays = ui.global::<ui::Displays>();
        let split = &edit.split;
        let name_of = |part: (u8, u8)| match edit.outputs.get(&part) {
            Some((Some(name), _)) => name.clone(),
            _ => self.default_output_name(&edit.label, split, part),
        };
        let screen_of = |part: &(u8, u8)| edit.outputs.get(part).map_or(0, |(_, screen)| *screen);
        let outputs: Vec<EditOutput> = split
            .parts()
            .map(|part| EditOutput {
                column: i32::from(part.0),
                row: i32::from(part.1),
                name: name_of(part).into(),
                on: split.is_on(part),
                selected: edit.selected.contains(&part),
            })
            .collect();
        displays.set_edit_columns(i32::from(split.columns));
        displays.set_edit_rows(i32::from(split.rows));
        displays.set_edit_outputs(ModelRc::new(VecModel::from(outputs)));
        let size = self
            .displays
            .iter()
            .find(|display| display.label == edit.label)
            .map(|display| (display.width, display.height))
            .filter(|(width, height)| *width > 0 && *height > 0)
            .unwrap_or((16, 9));
        displays.set_edit_aspect(size.0 as f32 / size.1 as f32);
        // Several chosen: no name, and a blank screen if theirs differ.
        let several = edit.selected.len() > 1;
        displays.set_edit_several(several);
        displays.set_edit_output_name(if several {
            String::new().into()
        } else {
            name_of(edit.selected[0]).into()
        });
        let first = screen_of(&edit.selected[0]);
        let screen = if edit.selected.iter().all(|part| screen_of(part) == first) {
            first
        } else {
            -1
        };
        let on = edit.selected.iter().all(|part| split.is_on(*part));
        displays.set_edit_output_screen(screen);
        displays.set_edit_output_on(on);
        if let Some(edit) = &mut self.display_edit {
            edit.shown_screen = screen;
            edit.shown_on = on;
        }
    }

    /// What an output is called until the user names it (see
    /// [`output_name`]).
    fn default_output_name(&self, display: &str, split: &DisplaySplit, part: (u8, u8)) -> String {
        let number = split.parts().position(|other| other == part).unwrap_or(0) + 1;
        output_name(&self.display_name(display), number)
    }

    /// Gives display or output `label` screen `index` (0 Default, then the
    /// screens in Overlays order), without sending the screens yet.
    fn store_screen(&self, label: &str, index: i32) {
        let (screens, _) = self.display_screens();
        let screen = usize::try_from(index)
            .ok()
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| screens.get(index))
            .map(|(id, _)| *id);
        if let Some(database) = self.database()
            && let Err(error) = database.set_display_screen(label, screen)
        {
            show_error("Couldn't save the display's screen", &error.to_string());
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/output/display_edit.rs"]
mod tests;
