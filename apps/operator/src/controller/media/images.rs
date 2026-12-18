//! Pictures in the library database (ADR-0009). (Videos aren't removed
//! automatically: a saved playlist may still need one, ADR-0011.)
//!
//! The operator stores every picture it adds or opens in the database's
//! `images` table; slides refer to them by name, and the output engine
//! reads them from there. A picture is kept only while something uses it:
//! a library deck, the open playlist, the library deck being viewed, undo
//! history or the clipboard. [`Controller::clean_up_images`] removes the
//! rest, so a playlist's pictures leave the database once it is closed
//! (unless its decks were added to the library).

use crate::controller::Controller;
use crate::controller::show::slides::clipboard::Clipboard;
use model::{ImageId, Slide, StoredImage};

impl Controller {
    /// Stores pictures (from a file being opened or imported).
    pub(crate) fn store_images(&self, images: &[StoredImage]) {
        let Some(database) = self.database() else {
            return;
        };
        for image in images {
            if let Err(error) = database.put_image(image) {
                tracing::warn!(%error, image = image.id.as_str(), "couldn't store a picture");
            }
        }
    }

    /// Stores a picture imported from a file, with that file's name (only
    /// in the database: files carry pictures without names).
    pub(crate) fn store_picture_from(&self, image: &StoredImage, path: &std::path::Path) {
        self.store_images(std::slice::from_ref(image));
        let Some(database) = self.database() else {
            return;
        };
        let name = crate::controller::media::videos::adding::file_name(path);
        if let Err(error) = database.name_image(&image.id, &name) {
            tracing::warn!(%error, image = image.id.as_str(), "couldn't name a picture");
        }
    }

    /// The stored pictures `slides` use, to save with them in a file.
    pub(crate) fn images_of<'a>(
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
    pub(crate) fn clean_up_images(&self) {
        let Some(database) = self.database() else {
            return;
        };
        match database.remove_unused_images(&self.images_in_use()) {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "removed pictures nothing uses"),
            Err(error) => tracing::warn!(%error, "couldn't remove unused pictures"),
        }
        // Sounds go the same way (ADR-0012).
        self.clean_up_sounds();
    }

    /// Every picture the operator has open: the playlist, the viewed
    /// library deck, their undo history, the props', themes' and screens'
    /// undo history, and the clipboards.
    fn images_in_use(&self) -> Vec<ImageId> {
        self.with_slides_in_use(|slides| model::images_used(slides.iter().copied()))
    }

    /// Calls `use_slides` with every slide the operator has open (see
    /// `images_in_use`).
    pub(crate) fn with_slides_in_use<T>(&self, use_slides: impl FnOnce(Vec<&Slide>) -> T) -> T {
        let copied_elements = match &self.clipboard {
            Some(Clipboard::Elements(elements)) => Some(Slide {
                elements: elements.clone(),
                ..Slide::default()
            }),
            _ => None,
        };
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
        slides.extend(self.design_slides_in_use());
        if let Some(Clipboard::Slides(copied)) = &self.clipboard {
            slides.extend(copied.iter().map(|(slide, _)| slide));
        }
        slides.extend(copied_elements.as_ref());
        use_slides(slides)
    }
}
