//! Dropping pictures, videos and sounds into a slide of the Show grid
//! (ADR-0006).
//!
//! The slide is the one under the mouse when the files were dropped (or,
//! where the system doesn't say where the mouse is, the selected slide).
//! Pictures and videos go on top of the slide, filling it as far as they
//! can without changing their shape (centered); sounds go to its top-right
//! corner. Several files all go into that slide. Pictures are converted and
//! videos and sounds copied in the background, then placed, if that slide
//! is still in what the grid shows.

use crate::controller::Controller;
use crate::controller::editor::state::EditorPlace;
use database::DeckId;
use model::{AudioBox, Element, Frame, ImageBox, SlideSize, StoredMedia, VideoBox};
use std::path::PathBuf;

/// Space between a sound's icon and the slide's edges, in slide pixels.
const ICON_MARGIN: u32 = 40;

/// The slide the Show grid's slide `index` is, in what it showed: the
/// playlist (`source` `None`) or an opened library deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShowSlide {
    source: Option<DeckId>,
    index: usize,
}

/// Where an added video or sound goes once it is copied.
#[derive(Debug, Clone)]
pub(crate) enum MediaTarget {
    /// The slide being edited (Add Element, or dropped in the Edit tab).
    Editor(EditorPlace),
    /// A slide of the Show grid it was dropped on (ADR-0006).
    Show(ShowSlide),
}

impl Controller {
    /// Files dropped on the Show tab, over slide `index` of the grid (or the
    /// selected slide): pictures, videos and sounds go into it.
    pub(crate) fn drop_into_show_slide(
        &mut self,
        index: usize,
        pictures: Vec<PathBuf>,
        videos: Vec<PathBuf>,
        sounds: Vec<PathBuf>,
    ) {
        let slide = ShowSlide {
            source: self.viewing.as_ref().map(|(id, _)| *id),
            index,
        };
        tracing::info!(
            slide = index,
            pictures = pictures.len(),
            videos = videos.len(),
            sounds = sounds.len(),
            "files dropped into a slide"
        );
        for path in pictures {
            let slide = slide.clone();
            let spawned = std::thread::Builder::new()
                .name("add-picture".into())
                .spawn(move || {
                    let result = media::import_file(&path);
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::controller::with_controller(|controller| {
                            controller.show_picture_ready(&slide, &path, result);
                        });
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "couldn't start converting a picture");
            }
        }
        if !videos.is_empty() {
            self.add_videos(
                videos,
                MediaTarget::Show(slide.clone()),
                model::MediaKind::Video,
            );
        }
        if !sounds.is_empty() {
            self.add_videos(sounds, MediaTarget::Show(slide), model::MediaKind::Audio);
        }
    }

    /// A dropped picture is converted: stored, and put on its slide.
    fn show_picture_ready(
        &mut self,
        slide: &ShowSlide,
        path: &std::path::Path,
        result: Result<model::StoredImage, media::MediaError>,
    ) {
        let image = match result {
            Ok(image) => image,
            Err(error) => {
                crate::controller::window::show_error(
                    "Couldn't add the picture",
                    &error.to_string(),
                );
                return;
            }
        };
        self.store_picture_from(&image, path);
        let placed = self.put_on_shown_slide(slide, |size| {
            let mut picture = ImageBox::new_on(size, image.id.clone(), image.width, image.height);
            picture.frame = fitting(size, image.width, image.height);
            Element::Image(picture)
        });
        if !placed {
            not_placed("The picture");
        }
    }

    /// Puts an added video or sound where it was going (`target`).
    pub(crate) fn place_media(&mut self, target: &MediaTarget, media: &StoredMedia) -> bool {
        match target {
            MediaTarget::Editor(place) => self.editor_put_video(place, media),
            MediaTarget::Show(slide) => self.put_on_shown_slide(slide, |size| match media.kind {
                model::MediaKind::Video => {
                    let mut video =
                        VideoBox::new_on(size, media.id.clone(), media.width, media.height);
                    video.frame = fitting(size, media.width, media.height);
                    Element::Video(video)
                }
                model::MediaKind::Audio => {
                    let mut sound = AudioBox::new_on(size, media.id.clone());
                    sound.frame.x =
                        size.width.saturating_sub(AudioBox::ICON_SIZE + ICON_MARGIN) as i32;
                    sound.frame.y = ICON_MARGIN as i32;
                    Element::Audio(sound)
                }
            }),
        }
    }

    /// Adds `make`'s element on top of slide `slide` of what the grid shows,
    /// if the grid still shows the same playlist or deck, and saves it like
    /// any change to it. Returns false if it couldn't.
    fn put_on_shown_slide(
        &mut self,
        slide: &ShowSlide,
        make: impl FnOnce(SlideSize) -> Element,
    ) -> bool {
        if self.viewing.as_ref().map(|(id, _)| *id) != slide.source {
            return false;
        }
        let element = make(self.shown_slide_size(slide.index));
        let Some(shown) = self.shown_slide_mut(slide.index) else {
            return false;
        };
        shown.elements.push(element);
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
        true
    }
}

/// Says a dropped file couldn't be placed (what the grid shows changed).
pub(crate) fn not_placed(what: &str) {
    crate::controller::window::show_error(
        "Not placed",
        &format!(
            "{what} was added, but the playlist or deck it was dropped on isn't shown any more, \
             so it wasn't placed. Drop it again."
        ),
    );
}

/// The largest frame of `width` x `height`'s shape that fits a slide of
/// `size`, centered (ADR-0006).
fn fitting(size: SlideSize, width: u32, height: u32) -> Frame {
    if width == 0 || height == 0 {
        return Frame::centered(size, size.width, size.height);
    }
    let scale =
        (f64::from(size.width) / f64::from(width)).min(f64::from(size.height) / f64::from(height));
    let fitted = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    Frame::centered(size, fitted(width), fitted(height))
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/show/drops.rs"]
mod tests;
