//! Who holds what (ADR-0024): an element selected in Edit is held by its
//! person until they let it go, and nobody else may select, change or
//! delete it. Each person tells the master the slide they have open and
//! the elements they hold; the master settles two people taking the same
//! element at once (whoever it heard from first keeps it) and tells
//! everyone.

use super::people::color_from_number;
use super::wire::ToMaster;
use crate::controller::{Controller, with_controller_later};
use model::Slide;
use slint::Color;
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

    /// What this person has open and holds now.
    fn own_holding(&self) -> Holding {
        let Some(slide) = self.slide_held_open() else {
            return (None, Vec::new());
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
    }
}
