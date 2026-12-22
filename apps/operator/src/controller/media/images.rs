//! Pictures in the library (ADR-0009).
//!
//! The operator stores every picture it adds or opens in the pictures'
//! folder, with a record in the database; slides refer to them by name,
//! and the output engine reads them from there. Pictures stay until purged
//! in Settings → Images (`image_settings.rs`), since a saved playlist may
//! still use one.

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

    /// Every picture the operator has open: the playlist, the viewed
    /// library deck, their undo history, the props', themes' and screens'
    /// undo history, and the clipboards.
    pub(crate) fn images_in_use(&self) -> Vec<ImageId> {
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
