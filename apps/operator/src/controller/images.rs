//! Pictures in the library database (ADR-0023).
//!
//! The operator stores every picture it adds or opens in the database's
//! `images` table; slides refer to them by name, and the output engine
//! reads them from there. A picture is kept only while something uses it:
//! a library deck, the open playlist, the library deck being viewed, undo
//! history or the clipboard. [`Controller::clean_up_images`] removes the
//! rest, so a playlist's pictures leave the database once it is closed
//! (unless its decks were added to the library).

use super::Controller;
use super::slides::Clipboard;
use model::{ImageId, Slide, StoredImage};

impl Controller {
    /// Stores pictures (from a file being opened or imported).
    pub(super) fn store_images(&self, images: &[StoredImage]) {
        let Some(database) = self.database() else {
            return;
        };
        for image in images {
            if let Err(error) = database.put_image(image) {
                tracing::warn!(%error, image = image.id.as_str(), "couldn't store a picture");
            }
        }
    }

    /// The stored pictures `slides` use, to save with them in a file.
    pub(super) fn images_of<'a>(
        &self,
        slides: impl IntoIterator<Item = &'a Slide>,
    ) -> Vec<StoredImage> {
        let Some(database) = self.database() else {
            return Vec::new();
        };
        model::images_used(slides)
            .iter()
            .filter_map(|id| match database.image(id) {
                Ok(Some(image)) => Some(image),
                Ok(None) => {
                    tracing::warn!(image = id.as_str(), "a picture to save wasn't found");
                    None
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't read a picture");
                    None
                }
            })
            .collect()
    }

    /// Removes the pictures nothing uses any more: run when a playlist is
    /// closed or replaced, library decks are deleted, and on quit.
    pub(super) fn clean_up_images(&self) {
        let Some(database) = self.database() else {
            return;
        };
        let in_use = self.images_in_use();
        match database.remove_unused_images(&in_use) {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "removed pictures nothing uses"),
            Err(error) => tracing::warn!(%error, "couldn't remove unused pictures"),
        }
    }

    /// Every picture the operator has open: the playlist, the viewed
    /// library deck, their undo history and the clipboard.
    fn images_in_use(&self) -> Vec<ImageId> {
        let mut slides: Vec<&Slide> = self.presentation.slides().collect();
        for state in self.presentation_history.states() {
            slides.extend(state.slides());
        }
        if let Some((_, deck)) = &self.viewing {
            slides.extend(&deck.slides);
        }
        for state in self.deck_history.states() {
            slides.extend(&state.slides);
        }
        let mut in_use = model::images_used(slides);
        in_use.extend(self.design_images_in_use());
        match &self.clipboard {
            Some(Clipboard::Slides(copied)) => {
                in_use.extend(model::images_used(copied.iter().map(|(slide, _)| slide)));
            }
            Some(Clipboard::Elements(elements)) => {
                in_use.extend(elements.iter().filter_map(model::Element::image).cloned());
            }
            None => {}
        }
        in_use
    }
}
