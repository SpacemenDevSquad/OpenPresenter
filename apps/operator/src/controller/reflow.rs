//! The Reflow tab (ADR-0006): every slide the grid shows, as
//! plain text, to fix typos and change words quickly without touching how
//! anything looks.
//!
//! Each text box of each slide is one field, under the slide's number and
//! its section's name and color, with each deck's title above its slides and
//! the dividers between.
//! Typing changes only the text: the box keeps its font, size, color and
//! place, and styled parts keep their style where their text wasn't
//! changed (`TextBox::set_text`). Edits apply a moment after typing stops,
//! so the grid, thumbnails and a live slide follow along; each pause is one
//! undo step.
//!
//! **Insert Slide Break** (or ⌘Enter) splits a slide at the cursor into
//! two that look the same; **Delete Slide Break** (or Backspace at the very
//! start of any of a slide's fields) joins it onto the slide before (in the
//! same deck). ⌘Z in a
//! field undoes the last change to the slides, as everywhere in the Show
//! tab, not just the field's typing.

use super::Controller;
use super::slides::locate_slide;
use crate::ui::ReflowRow;
use model::{Element, Item, ItemKind, SlideSize};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use std::time::Duration;

/// How long after the last key an edit applies.
const APPLY_AFTER: Duration = Duration::from_millis(250);

/// The Reflow tab's state.
#[derive(Default)]
pub(super) struct ReflowState {
    /// The rows shown, changed in place while typing so fields keep focus.
    rows: Rc<VecModel<ReflowRow>>,
    /// Typed text waiting to apply: (slide, element) → text.
    pending: Vec<(usize, usize, String)>,
    timer: slint::Timer,
    /// Edits are being applied: the grid is redrawn, but the rows (and the
    /// field being typed in) stay as they are.
    applying: bool,
    /// The window shows `rows` (given to it once, then changed in place).
    attached: bool,
}

impl Controller {
    /// Fills the Reflow tab from what the grid shows (after it changed).
    /// Not while Reflow's own edits apply: the rows already show them.
    pub(super) fn show_reflow(&mut self) {
        if self.reflow.applying {
            return;
        }
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows = rows_for(&self.shown_items);
        // Changed in place, not replaced: the fields stay, so the one being
        // typed in keeps the cursor (through an undo, say).
        let model = &self.reflow.rows;
        let count = rows.len();
        for (index, row) in rows.into_iter().enumerate() {
            if index >= model.row_count() {
                model.push(row);
            } else if model.row_data(index).as_ref() != Some(&row) {
                model.set_row_data(index, row);
            }
        }
        while model.row_count() > count {
            model.remove(model.row_count() - 1);
        }
        if !self.reflow.attached {
            self.reflow.attached = true;
            ui.set_reflow_rows(ModelRc::from(self.reflow.rows.clone()));
        }
    }

    /// A field was typed in: applies once typing pauses.
    pub fn reflow_edited(&mut self, row: i32, text: &str) {
        let Some(found) = self.reflow_row(row) else {
            return;
        };
        let (slide, element) = (found.slide as usize, found.element as usize);
        // The row keeps what was typed (it is only rebuilt by other edits).
        self.reflow.rows.set_row_data(
            row as usize,
            ReflowRow {
                text: text.into(),
                ..found
            },
        );
        self.reflow
            .pending
            .retain(|(pending_slide, pending_element, _)| {
                (*pending_slide, *pending_element) != (slide, element)
            });
        self.reflow.pending.push((slide, element, text.to_string()));
        self.reflow
            .timer
            .start(slint::TimerMode::SingleShot, APPLY_AFTER, || {
                crate::with_controller(|controller| controller.reflow_apply());
            });
    }

    /// Applies what was typed: each box gets its new text (keeping its
    /// look), and the playlist or deck is saved like any edit.
    pub(super) fn reflow_apply(&mut self) {
        self.reflow.timer.stop();
        let pending = std::mem::take(&mut self.reflow.pending);
        if pending.is_empty() {
            return;
        }
        let mut changed = false;
        for (slide, element, text) in pending {
            if let Some(Element::Text(text_box)) = self
                .shown_slide_mut(slide)
                .and_then(|slide| slide.elements.get_mut(element))
                && text_box.text != text
            {
                text_box.set_text(text);
                changed = true;
            }
        }
        if !changed {
            return;
        }
        self.reflow.applying = true;
        match &self.viewing {
            Some(_) => {
                self.save_viewed_deck();
                self.show_grid();
            }
            None => {
                self.mark_presentation_edited();
                self.send_presentation(true);
                self.show_title();
                self.presentation_changed();
            }
        }
        self.editor_refresh();
        self.reflow.applying = false;
    }

    /// A field got the focus: its slide is selected in the grid (not
    /// live), and the grid scrolls to it.
    pub fn reflow_focused(&mut self, row: i32) {
        let Some(found) = self.reflow_row(row).filter(|found| found.slide >= 0) else {
            return;
        };
        let slide = found.slide as usize;
        self.slide_selection = vec![slide];
        self.selection_anchor = Some(slide);
        self.show_slide_selection();
        let (item, position) = match &self.viewing {
            Some(_) => (0, slide),
            None => match locate_slide(&self.presentation.items, slide) {
                Some(found) => found,
                None => return,
            },
        };
        self.scroll_grid_to(item, Some(position));
    }

    /// Insert Slide Break (or ⌘Enter) in field `row`, with the cursor at
    /// byte `at` of its text: the slide splits in two there (ADR-0006).
    pub fn reflow_break(&mut self, row: i32, at: i32) {
        let Some(found) = self.reflow_row(row).filter(|found| found.element >= 0) else {
            return;
        };
        self.reflow_apply();
        let (slide, element) = (found.slide as usize, found.element as usize);
        let size = self.shown_slide_size(slide);
        let Some(next) = self
            .shown_slide_mut(slide)
            .and_then(|shown| shown.split_at(element, at.max(0) as usize))
        else {
            return;
        };
        // Inserting saves both changes as one step and redraws.
        self.insert_reflowed(slide, next, size);
        // Typing carries on at the start of the new slide.
        self.focus_reflow(slide + 1, Some(element), 0);
    }

    /// Delete Slide Break in field `row`, or Backspace at its start (any of a
    /// slide's fields):
    /// the slide joins onto the one before, in the same deck (ADR-0006).
    pub fn reflow_merge(&mut self, row: i32) {
        let Some(found) = self
            .reflow_row(row)
            .filter(|found| found.slide > 0 && found.element >= 0)
        else {
            return;
        };
        self.reflow_apply();
        let slide = found.slide as usize;
        if !self.same_deck(slide - 1, slide) {
            return;
        }
        let Some(next) = self.shown_slide(slide) else {
            return;
        };
        // Which text box Backspace was pressed in, counted among them.
        let joining = text_box_indices(&next)
            .iter()
            .position(|&index| index == found.element as usize)
            .unwrap_or(0);
        let Some(previous) = self.shown_slide_mut(slide - 1) else {
            return;
        };
        // The box it joins into, and where the joined text starts there,
        // to put the cursor.
        let boxes = text_box_indices(previous);
        let target = boxes.get(joining).or(boxes.last()).copied();
        let join = match target.and_then(|index| previous.elements.get(index)) {
            Some(Element::Text(text_box)) if !text_box.text.is_empty() => text_box.text.len() + 1,
            _ => 0,
        };
        if !previous.merge(&next, joining) {
            return;
        }
        self.delete_slides(&[slide]);
        self.focus_reflow(slide - 1, target, join as i32);
    }

    /// Inserts `next` (split from slide `slide`) right after it.
    fn insert_reflowed(&mut self, slide: usize, next: model::Slide, size: SlideSize) {
        self.insert_slides(Some(slide), vec![(next, size)]);
    }

    /// The row `row` of the Reflow tab.
    fn reflow_row(&self, row: i32) -> Option<ReflowRow> {
        self.reflow.rows.row_data(usize::try_from(row).ok()?)
    }

    /// Puts the cursor in slide `slide`'s field for text box `element` (its
    /// first field if `None`), at byte `at`.
    fn focus_reflow(&self, slide: usize, element: Option<usize>, at: i32) {
        let rows = &self.reflow.rows;
        let wanted = (0..rows.row_count()).find(|&index| {
            rows.row_data(index).is_some_and(|row| {
                row.slide == slide as i32
                    && match element {
                        Some(element) => row.element == element as i32,
                        None => row.first,
                    }
            })
        });
        if let (Some(row), Some(ui)) = (wanted, self.ui.upgrade()) {
            ui.set_reflow_focus_offset(at);
            ui.set_reflow_focus(row as i32);
            ui.set_reflow_focus_serial(ui.get_reflow_focus_serial().wrapping_add(1));
        }
    }

    /// A copy of slide `index` of what the grid shows.
    fn shown_slide(&self, index: usize) -> Option<model::Slide> {
        self.shown_items
            .iter()
            .flat_map(|item| &item.slides)
            .nth(index)
            .cloned()
    }

    /// Whether slides `a` and `b` of what the grid shows are in one deck.
    fn same_deck(&self, a: usize, b: usize) -> bool {
        match &self.viewing {
            Some(_) => true,
            None => {
                let items = &self.presentation.items;
                matches!(
                    (locate_slide(items, a), locate_slide(items, b)),
                    (Some((first, _)), Some((second, _))) if first == second
                )
            }
        }
    }
}

/// Where `slide`'s text boxes are among its elements.
fn text_box_indices(slide: &model::Slide) -> Vec<usize> {
    slide
        .elements
        .iter()
        .enumerate()
        .filter(|(_, element)| matches!(element, Element::Text(_)))
        .map(|(index, _)| index)
        .collect()
}

/// The rows for `items`: dividers, and each deck's title and slides,
/// numbered from 1 in every deck.
fn rows_for(items: &[Item]) -> Vec<ReflowRow> {
    let mut rows = Vec::new();
    let mut index = 0usize;
    for item in items {
        if let ItemKind::Divider { color } = item.kind {
            rows.push(ReflowRow {
                heading: item.title.as_str().into(),
                divider: true,
                divider_color: super::editor::to_slint_color(color),
                slide: -1,
                element: -1,
                ..ReflowRow::default()
            });
            continue;
        }
        rows.push(ReflowRow {
            heading: if item.title.is_empty() {
                "Untitled".into()
            } else {
                item.title.as_str().into()
            },
            slide: -1,
            element: -1,
            ..ReflowRow::default()
        });
        // A section's color runs down its slides until the next label.
        let mut section: Option<slint::Color> = None;
        for (place, slide) in item.slides.iter().enumerate() {
            if let Some(label) = &slide.label {
                section = Some(super::editor::to_slint_color(label.color));
            }
            let label: SharedString = slide
                .label
                .as_ref()
                .map(|label| label.name.as_str().into())
                .unwrap_or_default();
            let boxes: Vec<(usize, &str)> = slide
                .elements
                .iter()
                .enumerate()
                .filter_map(|(element, found)| match found {
                    // A screen's box showing another slide's text isn't
                    // its own text (ADR-0010).
                    Element::Text(text_box) if text_box.text_source.is_none() => {
                        Some((element, text_box.text.as_str()))
                    }
                    _ => None,
                })
                .collect();
            let row = |element: i32, text: &str, first: bool| ReflowRow {
                heading: SharedString::new(),
                divider: false,
                divider_color: slint::Color::default(),
                slide: index as i32,
                element,
                first,
                joins: place > 0 && element >= 0,
                disabled: slide.disabled,
                number: if first {
                    format!("Slide {}", place + 1).into()
                } else {
                    SharedString::new()
                },
                label: if first {
                    label.clone()
                } else {
                    SharedString::new()
                },
                has_section: section.is_some(),
                section_color: section.unwrap_or_default(),
                text: text.into(),
            };
            if boxes.is_empty() {
                rows.push(row(-1, "", true));
            }
            for (position, (element, text)) in boxes.iter().enumerate() {
                rows.push(row(*element as i32, text, position == 0));
            }
            index += 1;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Color, Slide};

    #[test]
    fn dividers_are_listed_and_every_deck_counts_from_one() {
        let deck = |title: &str| {
            Item::deck(
                title,
                SlideSize::default(),
                vec![Slide::default(), Slide::default()],
            )
        };
        let red = Color::rgba(200, 0, 0, 0xFF);
        let items = [deck("One"), Item::divider("Message", red), deck("Two")];
        let rows = rows_for(&items);
        let shown: Vec<&str> = rows
            .iter()
            .map(|row| match row.slide {
                -1 => row.heading.as_str(),
                _ => row.number.as_str(),
            })
            .collect();
        assert_eq!(
            shown,
            [
                "One", "Slide 1", "Slide 2", "Message", "Two", "Slide 1", "Slide 2"
            ]
        );
        let dividers: Vec<bool> = rows.iter().map(|row| row.divider).collect();
        assert_eq!(dividers.iter().filter(|divider| **divider).count(), 1);
        assert_eq!(rows[3].divider_color, slint::Color::from_rgb_u8(200, 0, 0));
        // Each row still knows its slide across the playlist.
        assert_eq!(rows[6].slide, 3);
    }
}
