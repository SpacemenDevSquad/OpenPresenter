//! Displays split into several outputs (Settings → Displays → Edit), for a
//! video splitter the computer sees as one display (ADR-0003).
//!
//! Each output then stands for a display everywhere: its own name, screen,
//! live preview, props and macro blocks, all by its label
//! ([`model::DisplaySplit::part_label`]). How a display is split is kept in
//! the operator's settings (`display.split.<label>`) and sent to the output
//! engine after connecting and on every change.

use crate::controller::Controller;
use crate::controller::window::show_error;
use model::{DisplaySplit, MAX_SPLIT};
use protocol::{Command, DisplayInfo, SplitDisplay};

/// Settings key prefix of how a display is split; an empty value is not
/// split.
const SETTING_PREFIX: &str = "display.split.";

impl Controller {
    /// How the display labeled `label` is split (1×1 if it isn't).
    pub(crate) fn split_of(&self, label: &str) -> DisplaySplit {
        if let Some(split) = self.display_splits.borrow().get(label) {
            return split.clone();
        }
        let split = self
            .database()
            .and_then(|database| {
                database
                    .setting(&format!("{SETTING_PREFIX}{label}"))
                    .ok()
                    .flatten()
            })
            .and_then(|saved| split_from_setting(&saved))
            .unwrap_or_default();
        self.display_splits
            .borrow_mut()
            .insert(label.to_string(), split.clone());
        split
    }

    /// Remembers how display `label` is split, and tells the output engine.
    pub(crate) fn save_split(&mut self, label: &str, split: &DisplaySplit) -> bool {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(
                &format!("{SETTING_PREFIX}{label}"),
                &split_to_setting(split),
            )
        {
            show_error("Couldn't split the display", &error.to_string());
            return false;
        }
        self.display_splits
            .borrow_mut()
            .insert(label.to_string(), split.clone());
        self.send_splits();
        true
    }

    /// Tells the output engine how the added displays are split. Sent after
    /// connecting and when a split changes.
    pub(crate) fn send_splits(&self) {
        let splits = self
            .displays
            .iter()
            .filter(|display| display.added)
            .map(|display| SplitDisplay {
                display: display.label.clone(),
                split: self.split_of(&display.label),
            })
            .filter(|split| split.split.is_split())
            .collect();
        self.link.send(Command::SetDisplaySplits { splits });
    }

    /// The outputs of the added displays, each as if it were a display of
    /// its own: what macros, props and screens pick from.
    pub(crate) fn added_outputs(&self) -> Vec<DisplayInfo> {
        self.outputs_of(self.displays.iter().filter(|display| display.added))
    }

    /// The outputs showing right now: what the live preview cycles through.
    pub(crate) fn showing_outputs(&self) -> Vec<DisplayInfo> {
        self.outputs_of(self.displays.iter().filter(|display| display.has_output))
    }

    /// `displays`, with each split one replaced by its outputs that are on.
    fn outputs_of<'a>(&self, displays: impl Iterator<Item = &'a DisplayInfo>) -> Vec<DisplayInfo> {
        displays
            .flat_map(|display| outputs_of_display(display, &self.split_of(&display.label)))
            .collect()
    }

    /// For an output of a split display: that display's label and the
    /// output's number, from 1 in reading order.
    pub(crate) fn output_parent(&self, label: &str) -> Option<(String, usize)> {
        self.displays
            .iter()
            .filter(|display| display.added)
            .find_map(|display| {
                let split = self.split_of(&display.label);
                if !split.is_split() {
                    return None;
                }
                split
                    .parts()
                    .position(|part| split.part_label(&display.label, part) == label)
                    .map(|index| (display.label.clone(), index + 1))
            })
    }
}

/// What output `number` (from 1, in reading order) of display
/// `display_name` is called until the user names it.
pub(crate) fn output_name(display_name: &str, number: usize) -> String {
    format!("{display_name} [Output {number}]")
}

/// `display`'s outputs that are on, as displays: each with its own label
/// and size. An unsplit display is its own one output.
fn outputs_of_display(display: &DisplayInfo, split: &DisplaySplit) -> Vec<DisplayInfo> {
    if !split.is_split() {
        return vec![display.clone()];
    }
    split
        .parts()
        .filter(|part| split.is_on(*part))
        .map(|part| {
            let [_, _, width, height] = split.part_rect(part, (display.width, display.height));
            DisplayInfo {
                label: split.part_label(&display.label, part),
                width,
                height,
                primary: false,
                capture: None,
                ..display.clone()
            }
        })
        .collect()
}

/// A split as saved: "2x2", then "off" and the outputs turned off as
/// "column,row" (e.g. "2x2 off 1,1"). Empty when not split.
fn split_to_setting(split: &DisplaySplit) -> String {
    if !split.is_split() {
        return String::new();
    }
    let mut text = format!("{}x{}", split.columns, split.rows);
    if !split.off.is_empty() {
        text.push_str(" off");
        for (column, row) in &split.off {
            text.push_str(&format!(" {column},{row}"));
        }
    }
    text
}

/// The split saved as `text` by [`split_to_setting`]; `None` if it isn't
/// one (or is empty).
fn split_from_setting(text: &str) -> Option<DisplaySplit> {
    let mut words = text.split_whitespace();
    let (columns, rows) = words.next()?.split_once('x')?;
    let size = |text: &str| {
        text.parse::<u8>()
            .ok()
            .filter(|count| (1..=MAX_SPLIT).contains(count))
    };
    let mut split = DisplaySplit {
        columns: size(columns)?,
        rows: size(rows)?,
        off: Vec::new(),
    };
    if words.next().is_some_and(|word| word != "off") {
        return None;
    }
    for word in words {
        let (column, row) = word.split_once(',')?;
        split.set_on((column.parse().ok()?, row.parse().ok()?), false);
    }
    Some(split)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/output/splits.rs"]
mod tests;
