//! The slide being edited, and saving its changes.

use crate::controller::Controller;
use model::{Element, Slide, SlideSize};

impl Controller {
    /// A drag ended: the slide is drawn whole again and saved.
    pub fn editor_finish_change(&mut self) {
        self.show_guides(&[]);
        self.drag_end();
        self.editor_slide_changed(true);
    }

    /// The edited slide changed. Redraws it and, with `commit`, saves the
    /// change and updates its thumbnail.
    pub(crate) fn editor_slide_changed(&mut self, commit: bool) {
        self.show_editor_elements();
        // While dragging, the slide behind the dragged elements doesn't
        // change: the window moves their sprites.
        if self.editor.drag.is_some() && !commit {
            return;
        }
        self.request_editor_image();
        if commit {
            self.save_edits();
            self.update_edited_thumbnail();
        }
    }

    /// Saves what is being edited (and records it for undo): a library
    /// deck to the database; the presentation is marked unsaved and sent to
    /// the output engine.
    pub(crate) fn save_edits(&mut self) {
        if self.editor.overlays_mode {
            self.save_design();
            return;
        }
        match &self.viewing {
            Some(_) => self.save_viewed_deck(),
            None => {
                self.mark_presentation_edited();
                self.send_presentation(true);
                self.show_title();
            }
        }
    }

    /// Copies of the selected elements, back to front.
    pub(crate) fn editor_selected_elements(&self) -> Vec<Element> {
        self.selected_elements()
            .into_iter()
            .map(|(_, element)| element.clone())
            .collect()
    }

    /// The slide being edited.
    pub(crate) fn editor_slide(&self) -> Option<&Slide> {
        let index = self.editor.slide?;
        if self.editor.overlays_mode {
            return self.current_design().map(|design| &design.slide);
        }
        match &self.viewing {
            Some((_, deck)) => deck.slides.get(index),
            None => self.presentation.slides().nth(index),
        }
    }

    pub(crate) fn editor_slide_mut(&mut self) -> Option<&mut Slide> {
        let index = self.editor.slide?;
        if self.editor.overlays_mode {
            return self.current_design_mut().map(|design| &mut design.slide);
        }
        match &mut self.viewing {
            Some((_, deck)) => deck.slides.get_mut(index),
            None => self
                .presentation
                .items
                .iter_mut()
                .flat_map(|item| item.slides.iter_mut())
                .nth(index),
        }
    }

    /// The size of the edited slide's deck.
    pub(crate) fn editor_slide_size(&self) -> SlideSize {
        if self.editor.overlays_mode {
            return self
                .current_design()
                .map(|design| design.slide_size)
                .unwrap_or_default();
        }
        match &self.viewing {
            Some((_, deck)) => deck.slide_size,
            None => self
                .editor
                .slide
                .map(|index| self.slide_size_at(index))
                .unwrap_or_default(),
        }
    }

    /// The playlist item holding the edited slide.
    pub(crate) fn editor_deck_index(&self) -> Option<usize> {
        crate::controller::show::slides::changes::locate_slide(
            &self.presentation.items,
            self.editor.slide?,
        )
        .map(|(item, _)| item)
    }

    /// The edited deck's slides, slide size and transition, to change them.
    pub(crate) fn editor_deck_mut(
        &mut self,
    ) -> Option<(&mut Vec<Slide>, &mut SlideSize, &mut model::Transition)> {
        // A prop or theme has no deck (its toolbar has no Slides tab).
        if self.editor.overlays_mode {
            return None;
        }
        let item = self.editor_deck_index();
        match &mut self.viewing {
            Some((_, deck)) => Some((&mut deck.slides, &mut deck.slide_size, &mut deck.transition)),
            None => {
                let item = self.presentation.items.get_mut(item?)?;
                Some((&mut item.slides, &mut item.slide_size, &mut item.transition))
            }
        }
    }

    pub(crate) fn editor_element_mut(&mut self, index: usize) -> Option<&mut Element> {
        self.editor_slide_mut()?.elements.get_mut(index)
    }

    /// The selected elements with their indexes, back to front.
    pub(crate) fn selected_elements(&self) -> Vec<(usize, &Element)> {
        let Some(slide) = self.editor_slide() else {
            return Vec::new();
        };
        self.editor
            .selected
            .iter()
            .filter_map(|index| Some((*index, slide.elements.get(*index)?)))
            .collect()
    }
}
