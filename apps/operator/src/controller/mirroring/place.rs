//! Keeping what is open and selected here in place while someone else's
//! change moves slides and elements around (ADR-0024): they are noted by
//! their tags before, and found again after.

use crate::controller::Controller;
use model::{Presentation, Slide};

/// What is open and selected, by tags.
pub(super) struct Place {
    /// The Edit tab's slide (the one to go back to while Overlays is
    /// open).
    editor_slide: Option<u64>,
    /// Its selected elements.
    selected: Vec<u64>,
    /// The text box being typed into.
    typing: Option<u64>,
    /// The Show grid's selected slides.
    slides: Vec<u64>,
    /// Where a Shift-click range starts.
    anchor: Option<u64>,
    /// The Playlist tab's item.
    item: Option<u64>,
}

/// The tag of the slide numbered `index` in running order.
pub(super) fn slide_tag(presentation: &Presentation, index: usize) -> Option<u64> {
    presentation
        .items
        .iter()
        .flat_map(|item| &item.slides)
        .nth(index)
        .map(|slide| slide.tag.raw())
}

/// Where the slide tagged `tag` is in running order.
pub(super) fn slide_index(presentation: &Presentation, tag: u64) -> Option<usize> {
    presentation
        .items
        .iter()
        .flat_map(|item| &item.slides)
        .position(|slide| slide.tag.raw() == tag)
}

fn slide_with(presentation: &Presentation, tag: Option<u64>) -> Option<&Slide> {
    let index = slide_index(presentation, tag?)?;
    presentation
        .items
        .iter()
        .flat_map(|item| &item.slides)
        .nth(index)
}

fn element_tags(slide: Option<&Slide>, indices: &[usize]) -> Vec<u64> {
    let Some(slide) = slide else {
        return Vec::new();
    };
    indices
        .iter()
        .filter_map(|index| slide.elements.get(*index))
        .map(|element| element.tag().raw())
        .collect()
}

fn element_indices(slide: Option<&Slide>, tags: &[u64]) -> Vec<usize> {
    let Some(slide) = slide else {
        return Vec::new();
    };
    tags.iter()
        .filter_map(|tag| {
            slide
                .elements
                .iter()
                .position(|element| element.tag().raw() == *tag)
        })
        .collect()
}

impl Controller {
    /// The Edit tab's slide in running order, while it edits the playlist.
    fn edited_playlist_slide(&self) -> Option<usize> {
        if self.viewing.is_some() {
            return None;
        }
        if self.editor.overlays_mode {
            self.editor.edit_slide
        } else {
            self.editor.slide
        }
    }

    /// Notes what is open and selected, before someone else's change.
    pub(super) fn place(&self) -> Place {
        let presentation = &self.presentation;
        let editor_slide = self
            .edited_playlist_slide()
            .and_then(|index| slide_tag(presentation, index));
        let slide = slide_with(presentation, editor_slide);
        let in_playlist = self.viewing.is_none();
        let slide_tags = |indices: &[usize]| -> Vec<u64> {
            indices
                .iter()
                .filter_map(|index| slide_tag(presentation, *index))
                .collect()
        };
        Place {
            editor_slide,
            selected: if self.editor.overlays_mode {
                Vec::new()
            } else {
                element_tags(slide, &self.editor.selected)
            },
            typing: element_tags(slide, &self.editor.typing.into_iter().collect::<Vec<_>>())
                .first()
                .copied()
                .filter(|_| !self.editor.overlays_mode),
            slides: if in_playlist {
                slide_tags(&self.slide_selection)
            } else {
                Vec::new()
            },
            anchor: self
                .selection_anchor
                .filter(|_| in_playlist)
                .and_then(|index| slide_tag(presentation, index)),
            item: self
                .playlist_selected
                .and_then(|index| presentation.items.get(index))
                .map(|item| item.tag.raw()),
        }
    }

    /// Finds again what [`Controller::place`] noted, and shows the editor
    /// and the grid's selection as they now are.
    pub(super) fn return_to(&mut self, place: Place) {
        let presentation = &self.presentation;
        let item = place.item.and_then(|tag| {
            presentation
                .items
                .iter()
                .position(|item| item.tag.raw() == tag)
        });
        self.playlist_selected = item;
        if self.viewing.is_none() {
            self.slide_selection = place
                .slides
                .iter()
                .filter_map(|tag| slide_index(presentation, *tag))
                .collect();
            self.selection_anchor = place.anchor.and_then(|tag| slide_index(presentation, tag));
            if let Some(tag) = place.editor_slide {
                let index = slide_index(presentation, tag);
                let slide = slide_with(presentation, Some(tag));
                if self.editor.overlays_mode {
                    self.editor.edit_slide = index.or(self.editor.edit_slide);
                } else {
                    self.editor.selected = element_indices(slide, &place.selected);
                    let typing =
                        element_indices(slide, &place.typing.into_iter().collect::<Vec<_>>());
                    self.editor.typing = typing.first().copied();
                    if index.is_some() {
                        self.editor.slide = index;
                    }
                }
            }
        }
        self.show_slide_selection();
        self.editor_refresh();
    }
}
