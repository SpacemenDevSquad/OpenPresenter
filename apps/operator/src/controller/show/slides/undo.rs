//! Undo and Redo, and saving a presentation from the library.

use crate::controller::Controller;

impl Controller {
    /// ⌘Z: undoes the last change to the playlist, or to the opened library
    /// deck while one is open.
    pub fn undo(&mut self) {
        self.editor.line_points.1.clear();
        self.editor_end_typing();
        // What was just typed in Reflow is saved first, so it is undone too.
        self.reflow_apply();
        if self.editing_overlays() {
            self.undo_design();
            return;
        }
        match &self.viewing {
            Some((_, deck)) => {
                if let Some(previous) = self.deck_history.undo(deck) {
                    self.restore_deck(previous);
                }
            }
            None => {
                if let Some(previous) = self.presentation_history.undo(&self.presentation) {
                    self.restore_presentation(previous);
                }
            }
        }
    }

    /// ⌘⇧Z: redoes what was undone.
    pub fn redo(&mut self) {
        self.editor.line_points.1.clear();
        self.editor_end_typing();
        self.reflow_apply();
        if self.editing_overlays() {
            self.redo_design();
            return;
        }
        match &self.viewing {
            Some((_, deck)) => {
                if let Some(next) = self.deck_history.redo(deck) {
                    self.restore_deck(next);
                }
            }
            None => {
                if let Some(next) = self.presentation_history.redo(&self.presentation) {
                    self.restore_presentation(next);
                }
            }
        }
    }

    fn restore_presentation(&mut self, presentation: model::Presentation) {
        self.presentation = presentation;
        self.unsaved = true;
        self.send_presentation(true);
        self.presentation_changed();
    }

    fn restore_deck(&mut self, deck: model::LibraryDeck) {
        if let Some((_, viewed)) = &mut self.viewing {
            *viewed = deck;
        }
        self.write_viewed_deck();
        self.show_grid();
    }

    /// The playlist changed: marks it unsaved and records the change for
    /// undo.
    pub(crate) fn mark_presentation_edited(&mut self) {
        self.unsaved = true;
        self.presentation_history.commit(&self.presentation);
    }

    /// The opened library deck changed: records it for undo and saves it.
    pub(crate) fn save_viewed_deck(&mut self) {
        if let Some((_, deck)) = &self.viewing {
            self.deck_history.commit(deck);
        }
        self.write_viewed_deck();
    }

    fn write_viewed_deck(&mut self) {
        let Some((id, deck)) = &self.viewing else {
            return;
        };
        let result = match self.database() {
            Some(database) => database.save_deck(*id, deck),
            None => return,
        };
        match result {
            Ok(()) => self.refresh_decks(),
            Err(error) => {
                crate::controller::window::show_error("Couldn't save the deck", &error.to_string())
            }
        }
    }
}
