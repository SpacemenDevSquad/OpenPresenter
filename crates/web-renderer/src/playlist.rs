//! A playlist sent by OpenPresenter, and its slides drawn as the audience
//! sees them: boxes showing a slide's words or the song's details filled
//! in (ADR-0010), videos as their posters, cameras and displays as gray
//! boxes.

use model::{ImageId, MediaId, Presentation, SlideSize, StoredImage};
use slide_render::{ImageSource, SlideRenderer};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Pictures and videos' posters, by their item names (`image/…` and
/// `poster/…`, ADR-0023), shared with the renderer.
type Pictures = Arc<Mutex<HashMap<String, StoredImage>>>;

/// A playlist's slides, drawn in a browser.
pub struct PlaylistView {
    renderer: SlideRenderer,
    pictures: Pictures,
    presentation: Presentation,
    ccli_license: Option<u32>,
}

impl Default for PlaylistView {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaylistView {
    /// An empty playlist, with no fonts or pictures yet.
    pub fn new() -> Self {
        let pictures = Pictures::default();
        let mut renderer = SlideRenderer::without_fonts();
        renderer.set_image_source(Box::new(SharedPictures(pictures.clone())));
        Self {
            renderer,
            pictures,
            presentation: Presentation::default(),
            ccli_license: None,
        }
    }

    /// Adds a font file's bytes.
    pub fn add_font(&mut self, bytes: Vec<u8>) {
        self.renderer.add_font(bytes);
    }

    /// Adds the picture or poster named `name`, a `postcard`
    /// [`StoredImage`]. False if it can't be read.
    pub fn add_picture(&mut self, name: &str, bytes: &[u8]) -> bool {
        let Ok(image) = postcard::from_bytes::<StoredImage>(bytes) else {
            return false;
        };
        self.pictures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_string(), image);
        self.renderer.forget_missing_pictures();
        true
    }

    /// The names of the pictures and posters slide `index` shows, to add
    /// before drawing it.
    pub fn pieces_of(&self, index: usize) -> Vec<String> {
        let Some(slide) = self.presentation.slides().nth(index) else {
            return Vec::new();
        };
        let images = model::images_used([slide])
            .into_iter()
            .map(|id| format!("image/{}", id.as_str()));
        let posters = model::videos_used([slide])
            .into_iter()
            .map(|media| format!("poster/{}", media.as_str()));
        images.chain(posters).collect()
    }

    /// Lets go of every picture and poster but those named `names`, and of
    /// the decoded copies: a phone can't hold a whole playlist's pictures.
    pub fn keep_pictures(&mut self, names: &[String]) {
        self.pictures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|name, _| names.contains(name));
        self.renderer
            .set_image_source(Box::new(SharedPictures(self.pictures.clone())));
    }

    /// Shows the playlist in `bytes`, a `postcard` [`Presentation`], with
    /// the church's CCLI license number. False, keeping the last one, if
    /// it can't be read.
    pub fn set_playlist(&mut self, bytes: &[u8], ccli_license: Option<u32>) -> bool {
        let Ok(presentation) = postcard::from_bytes::<Presentation>(bytes) else {
            return false;
        };
        self.presentation = presentation;
        self.ccli_license = ccli_license;
        true
    }

    /// How many slides it has, in running order.
    pub fn slide_count(&self) -> usize {
        self.presentation.slides().count()
    }

    /// The size slide `index` (in running order) is designed at.
    pub fn slide_size(&self, index: usize) -> Option<SlideSize> {
        self.presentation
            .slides_with_decks()
            .nth(index)
            .map(|(_, deck)| deck.slide_size)
    }

    /// Slide `index` drawn into a `width` × `height` image as it shows
    /// while live, with black bars if the shapes differ: RGBA, not
    /// premultiplied, as a browser's `ImageData` wants. `None` if there is
    /// no such slide or the size is invalid.
    pub fn render(&mut self, index: usize, width: u32, height: u32) -> Option<Vec<u8>> {
        let (slide, deck) = self.presentation.slides_with_decks().nth(index)?;
        let slides: Vec<model::Slide> = self.presentation.slides().cloned().collect();
        let song_info = deck.info.shown_lines(self.ccli_license);
        let shown = slide
            .with_text_sources(&slides, index, &song_info)
            .unwrap_or_else(|| slide.clone());
        let slide_size = deck.slide_size;
        let drawn = self
            .renderer
            .render(&shown, slide_size, width, height)
            .ok()?;
        let mut rgba = drawn.rgba;
        unpremultiply(&mut rgba);
        Some(rgba)
    }
}

/// Undoes premultiplied alpha in place.
fn unpremultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
}

/// The renderer's view of the pictures.
struct SharedPictures(Pictures);

impl SharedPictures {
    fn get(&self, name: String) -> Option<StoredImage> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&name)
            .cloned()
    }
}

impl ImageSource for SharedPictures {
    fn load(&self, id: &ImageId) -> Option<StoredImage> {
        self.get(format!("image/{}", id.as_str()))
    }

    fn poster(&self, media: &MediaId) -> Option<StoredImage> {
        self.get(format!("poster/{}", media.as_str()))
    }
}

#[cfg(test)]
#[path = "../tests/unit/playlist.rs"]
mod tests;
