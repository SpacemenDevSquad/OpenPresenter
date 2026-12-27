//! Who holds what (ADR-0024): an element selected in Edit is held by its
//! person until they let it go, and nobody else may select, change or
//! delete it. Each person tells the master the slide they have open and
//! the elements they hold; the master settles two people taking the same
//! element at once (whoever it heard from first keeps it) and tells
//! everyone.

use super::following::{REFLOW_SIDEBAR, SHOW_TAB};
use super::people::color_from_number;
use super::wire::ToMaster;
use crate::controller::{Controller, with_controller_later};
use crate::ui;
use model::Slide;
use slint::Color;
use slint::{ComponentHandle, Model};
use std::collections::HashMap;

/// The slide a person has open in Edit and the elements they hold, by
/// their tags.
pub(crate) type Holding = (Option<u64>, Vec<u64>);

impl Controller {
    /// The playlist's slide open in Edit, if the Edit tab is open on one
    /// (not a library deck's, a prop's or a theme's).
    fn slide_held_open(&self) -> Option<&Slide> {
        if !self.editor.editor_open.get() || self.editor.overlays_mode || self.viewing.is_some() {
            return None;
        }
        self.presentation.slides().nth(self.editor.slide?)
    }

    /// What this person has open and holds now: the slide open in Edit
    /// and its selected elements, or the box being typed in in Reflow.
    fn own_holding(&self) -> Holding {
        let Some(slide) = self.slide_held_open() else {
            return self.reflow_holding();
        };
        let elements = self
            .editor
            .selected
            .iter()
            .filter_map(|index| slide.elements.get(*index))
            .map(|element| element.tag().raw())
            .collect();
        (Some(slide.tag.raw()), elements)
    }

    /// The box being typed in in the Reflow tab, while it is shown.
    fn reflow_holding(&self) -> Holding {
        let reflow_shown = self.ui.upgrade().is_some_and(|ui| {
            let navigation = ui.global::<ui::Navigation>();
            navigation.get_current_tab() == SHOW_TAB
                && navigation.get_sidebar_tab() == REFLOW_SIDEBAR
        });
        let typed = self
            .reflow
            .typing
            .filter(|_| reflow_shown && self.viewing.is_none())
            .and_then(|(slide, element)| {
                let slide = self.presentation.slides().nth(slide)?;
                Some((slide.tag.raw(), slide.elements.get(element)?.tag().raw()))
            });
        match typed {
            Some((slide, element)) => (Some(slide), vec![element]),
            None => (None, Vec::new()),
        }
    }

    /// Typing in a Reflow row began or ended (-1: whichever it was).
    pub fn reflow_typing(&mut self, row: i32, on: bool) {
        let typed = usize::try_from(row)
            .ok()
            .and_then(|row| self.reflow.rows().row_data(row))
            .and_then(|row| {
                Some((
                    usize::try_from(row.slide).ok()?,
                    usize::try_from(row.element).ok()?,
                ))
            });
        if on {
            self.reflow.typing = typed;
        } else if row < 0 || self.reflow.typing == typed {
            self.reflow.typing = None;
        }
        self.holding_may_have_changed();
    }

    /// The color of whoever else holds text box `element` of slide `slide`
    /// of the playlist, if someone does.
    pub(crate) fn reflow_box_held(&self, slide: usize, element: usize) -> Option<Color> {
        if !self.mirroring_active() || self.viewing.is_some() {
            return None;
        }
        let element = self
            .presentation
            .slides()
            .nth(slide)?
            .elements
            .get(element)?;
        self.held_by_others().get(&element.tag().raw()).copied()
    }

    /// Whether someone else holds anything on slide `slide` of the
    /// playlist.
    pub(crate) fn slide_held(&self, slide: usize) -> bool {
        if !self.mirroring_active() || self.viewing.is_some() {
            return false;
        }
        let held = self.held_by_others();
        self.presentation.slides().nth(slide).is_some_and(|slide| {
            slide
                .elements
                .iter()
                .any(|element| held.contains_key(&element.tag().raw()))
        })
    }

    /// Marks the Reflow rows of boxes someone else holds.
    pub(crate) fn mark_reflow_held(&self, rows: &mut [ui::ReflowRow]) {
        if !self.mirroring_active() || self.viewing.is_some() {
            return;
        }
        for row in rows {
            let (Ok(slide), Ok(element)) =
                (usize::try_from(row.slide), usize::try_from(row.element))
            else {
                continue;
            };
            if let Some(color) = self.reflow_box_held(slide, element) {
                row.held = true;
                row.held_color = color;
            }
        }
    }

    /// The elements others hold, by tag, in their colors.
    pub(crate) fn held_by_others(&self) -> HashMap<u64, Color> {
        self.other_people()
            .into_iter()
            .flat_map(|person| {
                let color = color_from_number(person.color);
                person.elements.iter().map(move |tag| (*tag, color))
            })
            .collect()
    }

    /// The color of whoever else holds element `index` of the slide open in
    /// Edit, if someone does.
    pub(crate) fn element_held(&self, index: usize) -> Option<Color> {
        if !self.mirroring_active() {
            return None;
        }
        let element = self.slide_held_open()?.elements.get(index)?;
        self.held_by_others().get(&element.tag().raw()).copied()
    }

    /// The selection or the slide open in Edit may have changed: the
    /// others are told a moment from now, once, however many changes
    /// there were.
    pub(crate) fn holding_may_have_changed(&self) {
        if !self.mirroring_active() || self.mirroring.holding_pending.replace(true) {
            return;
        }
        with_controller_later(Controller::send_holding);
    }

    /// Tells the others what this person has open and holds, if it changed.
    fn send_holding(&mut self) {
        self.mirroring.holding_pending.set(false);
        // A pasted element is a copy until now: it mustn't hold its
        // original.
        model::retag_copies(&mut self.presentation);
        let holding = self.own_holding();
        if holding == self.mirroring.holding {
            return;
        }
        self.mirroring.holding = holding.clone();
        if let Some(joined) = &self.mirroring.joined {
            let (slide, elements) = holding;
            joined.send(&ToMaster::Holding { slide, elements });
        } else {
            self.send_people();
        }
    }

    /// Takes what others hold out of this person's selection: two people
    /// took the same element at once, and the master gave it to the other.
    /// True if anything was taken out.
    fn let_go_of_held(&mut self) -> bool {
        // Typing in Reflow too: what was typed there isn't applied.
        if let Some((slide, element)) = self.reflow.typing
            && self.reflow_box_held(slide, element).is_some()
        {
            self.reflow.typing = None;
            self.reflow_forget_pending(slide, element);
        }
        let held = self.held_by_others();
        let Some(slide) = self.slide_held_open() else {
            return false;
        };
        let is_held = |index: &usize| {
            slide
                .elements
                .get(*index)
                .is_some_and(|element| held.contains_key(&element.tag().raw()))
        };
        let typing_held = self.editor.typing.as_ref().is_some_and(is_held);
        let before = self.editor.selected.len();
        let kept: Vec<usize> = self
            .editor
            .selected
            .iter()
            .copied()
            .filter(|index| !is_held(index))
            .collect();
        self.editor.selected = kept;
        if typing_held {
            self.editor_end_typing();
        }
        typing_held || self.editor.selected.len() != before
    }

    /// Who is where changed: selections, faces, slides and elements show
    /// it.
    pub(crate) fn show_presence(&mut self) {
        if self.let_go_of_held() {
            self.show_editor_selection();
            self.show_editor_toolbar();
        }
        self.show_people();
        self.show_slide_presence();
        self.show_editor_elements();
        self.show_reflow();
    }
}
