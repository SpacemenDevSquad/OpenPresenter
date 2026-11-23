//! Slides and elements as things to add, delete, copy, paste and duplicate,
//! and undo/redo of every change to the playlist or opened library song.
//!
//! Slides are numbered across what the grid shows (the playlist, or the
//! opened library song). Copy and paste use the app's own clipboard, so a
//! slide or element pastes with all its settings; it isn't shared with
//! other apps.

use super::Controller;
use super::items::{LiveAfterRemoval, live_after_insertion, live_after_removal};
use model::{Element, Slide, SlideSize};

/// What was copied.
#[derive(Debug, Clone)]
pub(super) enum Clipboard {
    /// A whole slide, and the size it was made for.
    Slide(Slide, SlideSize),
    /// One element of a slide.
    Element(Element),
}

/// How far a pasted or duplicated element is moved from the original, so
/// it doesn't hide exactly on top of it.
const PASTE_OFFSET: i32 = 40;

impl Controller {
    // ---------------------------------------------------------------------
    // Slides
    // ---------------------------------------------------------------------

    /// Adds a blank slide after slide `index` (in the same song), or at the
    /// end of the first song with `None`.
    pub fn add_slide_after(&mut self, index: Option<usize>) {
        let size = self.shown_slide_size();
        self.insert_slide(index, Slide::blank(size));
    }

    /// Duplicates slide `index` right after it.
    pub fn duplicate_slide(&mut self, index: usize) {
        if let Some(slide) = self.shown_slide(index).cloned() {
            self.insert_slide(Some(index), slide);
        }
    }

    /// Copies slide `index` to the app's clipboard.
    pub fn copy_slide(&mut self, index: usize) {
        if let Some(slide) = self.shown_slide(index).cloned() {
            self.clipboard = Some(Clipboard::Slide(slide, self.shown_slide_size()));
        }
    }

    /// Pastes the copied slide after slide `index`, scaled to this slide
    /// size. Does nothing if what was copied is an element.
    pub fn paste_slide_after(&mut self, index: Option<usize>) {
        if let Some(Clipboard::Slide(slide, from)) = self.clipboard.clone() {
            let slide = slide.scaled(from, self.shown_slide_size());
            self.insert_slide(index, slide);
        }
    }

    /// Deletes slide `index`. (Undo brings it back.)
    pub fn delete_slide(&mut self, index: usize) {
        self.editor_end_typing();
        let removed = match &mut self.viewing {
            Some((_, song)) => (index < song.slides.len()).then(|| song.slides.remove(index)),
            None => {
                let Some((item, slide)) = locate_slide(&self.presentation.items, index) else {
                    return;
                };
                Some(self.presentation.items[item].slides.remove(slide))
            }
        };
        if removed.is_none() {
            return;
        }
        let live = live_after_removal(self.live.slide, index, 1);
        self.slides_changed(live, Some(index.saturating_sub(1)));
    }

    /// Inserts `slide` after slide `after`, or at the end of the first song
    /// when `after` is `None`.
    fn insert_slide(&mut self, after: Option<usize>, slide: Slide) {
        self.editor_end_typing();
        let new_index = match &mut self.viewing {
            Some((_, song)) => {
                let at = after.map_or(song.slides.len(), |index| {
                    (index + 1).min(song.slides.len())
                });
                song.slides.insert(at, slide);
                at
            }
            None => {
                let items = &mut self.presentation.items;
                let (item, at) = match after.and_then(|index| locate_slide(items, index)) {
                    Some((item, slide)) => (item, slide + 1),
                    None => match items.iter().position(|item| !item.is_divider()) {
                        Some(item) => (item, items[item].slides.len()),
                        None => return,
                    },
                };
                items[item].slides.insert(at, slide);
                let before: usize = items[..item].iter().map(|item| item.slides.len()).sum();
                before + at
            }
        };
        let live = live_after_insertion(self.live.slide, new_index);
        self.slides_changed(live, Some(new_index));
    }

    /// Slides were added or removed: saves, tells the output (keeping the
    /// live slide on the same slide), rebuilds the grid and selects
    /// `select` in the editor.
    pub(super) fn slides_changed(&mut self, live: LiveAfterRemoval, select: Option<usize>) {
        match &self.viewing {
            Some(_) => self.save_viewed_song(),
            None => {
                self.mark_presentation_edited();
                self.send_with_live(live);
                self.show_title();
            }
        }
        self.editor_select_slide_quietly(select);
        if self.viewing.is_some() {
            self.show_grid();
        } else {
            self.presentation_changed();
        }
    }

    /// The slide at `index` of what the grid shows.
    fn shown_slide(&self, index: usize) -> Option<&Slide> {
        match &self.viewing {
            Some((_, song)) => song.slides.get(index),
            None => self.presentation.slides().nth(index),
        }
    }

    // ---------------------------------------------------------------------
    // Keyboard and Edit menu in the editor
    // ---------------------------------------------------------------------

    /// ⌘C in the editor: the selected element, or the selected slide when
    /// the slide list was clicked last.
    pub fn editor_copy(&mut self) {
        match self.editor_target() {
            EditorTarget::Element(element) => self.clipboard = Some(Clipboard::Element(element)),
            EditorTarget::Slide(index) => self.copy_slide(index),
            EditorTarget::Nothing => {}
        }
    }

    /// ⌘V in the editor: a copied element goes onto the current slide; a
    /// copied slide goes after the current slide.
    pub fn editor_paste(&mut self) {
        match self.clipboard.clone() {
            Some(Clipboard::Element(element)) => self.paste_element(element),
            Some(Clipboard::Slide(..)) => self.paste_slide_after(self.editor_current_slide()),
            None => {}
        }
    }

    /// ⌘D in the editor: duplicates the selected element, or the slide.
    pub fn editor_duplicate(&mut self) {
        match self.editor_target() {
            EditorTarget::Element(element) => self.paste_element(element),
            EditorTarget::Slide(index) => self.duplicate_slide(index),
            EditorTarget::Nothing => {}
        }
    }

    /// Delete/Backspace in the editor: the selected element, or the slide.
    pub fn editor_delete(&mut self) {
        match self.editor_target() {
            EditorTarget::Element(_) => self.editor_delete_element(),
            EditorTarget::Slide(index) => self.delete_slide(index),
            EditorTarget::Nothing => {}
        }
    }

    fn editor_target(&self) -> EditorTarget {
        let slides_focused = self.ui.upgrade().is_some_and(|ui| {
            slint::ComponentHandle::global::<crate::Editor>(&ui).get_slides_focused()
        });
        if !slides_focused && let Some(element) = self.editor_selected_element() {
            return EditorTarget::Element(element.clone());
        }
        match self.editor_current_slide() {
            Some(index) => EditorTarget::Slide(index),
            None => EditorTarget::Nothing,
        }
    }

    // ---------------------------------------------------------------------
    // Undo and redo
    // ---------------------------------------------------------------------

    /// ⌘Z: undoes the last change to the playlist, or to the opened library
    /// song while one is open.
    pub fn undo(&mut self) {
        self.editor_end_typing();
        match &self.viewing {
            Some((_, song)) => {
                if let Some(previous) = self.song_history.undo(song) {
                    self.restore_song(previous);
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
        self.editor_end_typing();
        match &self.viewing {
            Some((_, song)) => {
                if let Some(next) = self.song_history.redo(song) {
                    self.restore_song(next);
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

    fn restore_song(&mut self, song: model::LibrarySong) {
        if let Some((_, viewed)) = &mut self.viewing {
            *viewed = song;
        }
        self.write_viewed_song();
        self.show_grid();
    }

    /// The playlist changed: marks it unsaved and records the change for
    /// undo.
    pub(super) fn mark_presentation_edited(&mut self) {
        self.unsaved = true;
        self.presentation_history.commit(&self.presentation);
    }

    /// The opened library song changed: records it for undo and saves it.
    pub(super) fn save_viewed_song(&mut self) {
        if let Some((_, song)) = &self.viewing {
            self.song_history.commit(song);
        }
        self.write_viewed_song();
    }

    fn write_viewed_song(&mut self) {
        let Some((id, song)) = &self.viewing else {
            return;
        };
        let result = match self.database() {
            Some(database) => database.save_song_slides(*id, song.slide_size, &song.slides),
            None => return,
        };
        match result {
            Ok(()) => self.refresh_songs(),
            Err(error) => super::show_error("Couldn't save the song", &error.to_string()),
        }
    }
}

/// What an editor shortcut acts on.
enum EditorTarget {
    Element(Element),
    Slide(usize),
    Nothing,
}

/// The item and slide within it for slide number `index` across `items`.
pub(super) fn locate_slide(items: &[model::Item], mut index: usize) -> Option<(usize, usize)> {
    for (item_index, item) in items.iter().enumerate() {
        if index < item.slides.len() {
            return Some((item_index, index));
        }
        index -= item.slides.len();
    }
    None
}

/// `element` moved by [`PASTE_OFFSET`] down and right.
pub(super) fn offset_copy(element: &Element) -> Element {
    let mut copy = element.clone();
    let frame = copy.frame_mut();
    frame.x += PASTE_OFFSET;
    frame.y += PASTE_OFFSET;
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::Item;

    #[test]
    fn slides_are_found_across_items_and_dividers() {
        let size = SlideSize::default();
        let items = vec![
            Item::song("A", vec![Slide::blank(size); 2]),
            Item::divider("Break", model::Color::WHITE),
            Item::song("B", vec![Slide::blank(size); 3]),
        ];
        assert_eq!(locate_slide(&items, 0), Some((0, 0)));
        assert_eq!(locate_slide(&items, 1), Some((0, 1)));
        assert_eq!(locate_slide(&items, 2), Some((2, 0)));
        assert_eq!(locate_slide(&items, 4), Some((2, 2)));
        assert_eq!(locate_slide(&items, 5), None);
    }

    #[test]
    fn pasted_elements_are_offset() {
        let element = Element::Rectangle(model::Rectangle::new_on(SlideSize::default()));
        let copy = offset_copy(&element);
        assert_eq!(copy.frame().x, element.frame().x + PASTE_OFFSET);
        assert_eq!(copy.frame().y, element.frame().y + PASTE_OFFSET);
    }
}
