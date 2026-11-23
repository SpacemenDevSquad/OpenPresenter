//! Slides and elements as things to add, delete, copy, paste and duplicate,
//! and undo/redo of every change to the playlist or opened library deck.
//!
//! Slides are numbered across what the grid shows (the playlist, or the
//! opened library deck). Copy and paste use the app's own clipboard, so a
//! slide or element pastes with all its settings; it isn't shared with
//! other apps.

use super::Controller;
use super::items::LiveAfterRemoval;
use model::{Element, Slide, SlideSize};
use slint::Model;

/// What was copied.
#[derive(Debug, Clone)]
pub(super) enum Clipboard {
    /// Whole slides, in order, and the size they were made for.
    Slides(Vec<Slide>, SlideSize),
    /// One element of a slide.
    Element(Element),
}

/// How far a pasted or duplicated element is moved from the original, so
/// it doesn't hide exactly on top of it.
const PASTE_OFFSET: i32 = 40;

impl Controller {
    // ---------------------------------------------------------------------
    // Selecting slides in the Show grid
    // ---------------------------------------------------------------------

    /// A slide in the Show grid was clicked. A plain click puts it live
    /// (unless a library deck is open) and clears the selection, so the
    /// live slide is never deleted or moved by accident; it becomes where a
    /// Shift range starts. Shift selects the range from there; ⌘ (Ctrl)
    /// adds or removes one slide. Shift and ⌘ clicks don't go live.
    pub fn slide_clicked(&mut self, index: usize, shift: bool, toggle: bool) {
        let anchor = self.selection_anchor.unwrap_or(index);
        if shift {
            self.slide_selection = (anchor.min(index)..=anchor.max(index)).collect();
        } else if toggle {
            match self
                .slide_selection
                .iter()
                .position(|selected| *selected == index)
            {
                Some(position) => {
                    self.slide_selection.remove(position);
                }
                None => {
                    self.slide_selection.push(index);
                    self.slide_selection.sort_unstable();
                }
            }
            self.selection_anchor = Some(index);
        } else {
            self.slide_selection.clear();
            self.selection_anchor = Some(index);
            self.go_to(index);
        }
        self.show_slide_selection();
    }

    /// The slides a menu action on slide `index` applies to: the whole
    /// selection if `index` is part of it, otherwise just that slide.
    fn targets(&self, index: usize) -> Vec<usize> {
        if self.slide_selection.contains(&index) {
            self.slide_selection.clone()
        } else {
            vec![index]
        }
    }

    /// Marks the selected slides in the grid.
    pub(super) fn show_slide_selection(&mut self) {
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.slide_selection.retain(|index| *index < count);
        self.selection_anchor = self.selection_anchor.filter(|index| *index < count);
        for index in 0..count {
            let selected = self.slide_selection.contains(&index);
            if let Some((model, row)) = self.locate(index)
                && let Some(mut data) = model.row_data(row)
                && data.selected != selected
            {
                data.selected = selected;
                model.set_row_data(row, data);
            }
        }
    }

    /// ⌘C in the Show tab: copies the selected slides.
    pub fn show_copy(&mut self) {
        let selection = self.slide_selection.clone();
        self.copy_slides(&selection);
    }

    /// ⌘V in the Show tab: pastes after the last selected slide, or after
    /// the last clicked one, or at the end of the first deck.
    pub fn show_paste(&mut self) {
        let after = self
            .slide_selection
            .last()
            .copied()
            .or(self.selection_anchor);
        self.paste_slides_after(after);
    }

    /// ⌘D in the Show tab: duplicates the selected slides.
    pub fn show_duplicate(&mut self) {
        let selection = self.slide_selection.clone();
        self.duplicate_slides(&selection);
    }

    /// Delete in the Show tab: deletes the selected slides.
    pub fn show_delete(&mut self) {
        let selection = self.slide_selection.clone();
        self.delete_slides(&selection);
    }

    // ---------------------------------------------------------------------
    // Slides
    // ---------------------------------------------------------------------

    /// A slide's right-click menu (grid or editor list), or the editor's +.
    pub(super) fn slide_menu_action(&mut self, action: super::SlideAction, index: Option<usize>) {
        use super::SlideAction;
        let targets = index.map(|index| self.targets(index)).unwrap_or_default();
        match action {
            SlideAction::AddAfter => self.add_slide_after(targets.last().copied().or(index)),
            SlideAction::PasteAfter => self.paste_slides_after(targets.last().copied().or(index)),
            SlideAction::Duplicate => self.duplicate_slides(&targets),
            SlideAction::Copy => self.copy_slides(&targets),
            SlideAction::Delete => self.delete_slides(&targets),
        }
    }

    /// Adds a blank slide after slide `index` (in the same deck), or at the
    /// end of the first deck with `None`.
    pub fn add_slide_after(&mut self, index: Option<usize>) {
        let size = self.shown_slide_size();
        self.insert_slides(index, vec![Slide::blank(size)]);
    }

    /// Duplicates `indices`: the copies go, in order, after the last one.
    pub fn duplicate_slides(&mut self, indices: &[usize]) {
        let slides = self.slides_at(indices);
        if !slides.is_empty() {
            self.insert_slides(indices.iter().max().copied(), slides);
        }
    }

    /// Copies `indices` to the app's clipboard.
    pub fn copy_slides(&mut self, indices: &[usize]) {
        let slides = self.slides_at(indices);
        if !slides.is_empty() {
            self.clipboard = Some(Clipboard::Slides(slides, self.shown_slide_size()));
        }
    }

    /// Pastes the copied slides after slide `index`, scaled to this slide
    /// size. Does nothing if what was copied is an element.
    pub fn paste_slides_after(&mut self, index: Option<usize>) {
        if let Some(Clipboard::Slides(slides, from)) = self.clipboard.clone() {
            let to = self.shown_slide_size();
            let slides = slides.iter().map(|slide| slide.scaled(from, to)).collect();
            self.insert_slides(index, slides);
        }
    }

    /// Deletes the slides at `indices`. (Undo brings them back.)
    pub fn delete_slides(&mut self, indices: &[usize]) {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        if indices.is_empty() {
            return;
        }
        self.editor_end_typing();
        let mut deleted = Vec::new();
        // From the back, so earlier numbers stay right.
        for &index in indices.iter().rev() {
            let removed = match &mut self.viewing {
                Some((_, deck)) => (index < deck.slides.len()).then(|| deck.slides.remove(index)),
                None => locate_slide(&self.presentation.items, index)
                    .map(|(item, slide)| self.presentation.items[item].slides.remove(slide)),
            };
            if removed.is_some() {
                deleted.push(index);
            }
        }
        if deleted.is_empty() {
            return;
        }
        deleted.sort_unstable();
        let live = live_after_deleting(self.live.slide, &deleted);
        let select = deleted[0].saturating_sub(1);
        self.slide_selection = vec![select];
        self.selection_anchor = Some(select);
        self.slides_changed(live, Some(select));
    }

    /// Inserts `slides` after slide `after`, or at the end of the first
    /// deck when `after` is `None`. They become the selection.
    fn insert_slides(&mut self, after: Option<usize>, slides: Vec<Slide>) {
        if slides.is_empty() {
            return;
        }
        self.editor_end_typing();
        let count = slides.len();
        let first = match &mut self.viewing {
            Some((_, deck)) => {
                let at = after.map_or(deck.slides.len(), |index| {
                    (index + 1).min(deck.slides.len())
                });
                deck.slides.splice(at..at, slides);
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
                items[item].slides.splice(at..at, slides);
                let before: usize = items[..item].iter().map(|item| item.slides.len()).sum();
                before + at
            }
        };
        let live = live_after_inserting(self.live.slide, first, count);
        self.slide_selection = (first..first + count).collect();
        self.selection_anchor = Some(first);
        self.slides_changed(live, Some(first));
    }

    /// Slides were added or removed: saves, tells the output (keeping the
    /// live slide on the same slide), rebuilds the grid and selects
    /// `select` in the editor.
    pub(super) fn slides_changed(&mut self, live: LiveAfterRemoval, select: Option<usize>) {
        match &self.viewing {
            Some(_) => self.save_viewed_deck(),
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

    /// Copies of the slides at `indices` of what the grid shows, in order.
    fn slides_at(&self, indices: &[usize]) -> Vec<Slide> {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        indices
            .into_iter()
            .filter_map(|index| match &self.viewing {
                Some((_, deck)) => deck.slides.get(index).cloned(),
                None => self.presentation.slides().nth(index).cloned(),
            })
            .collect()
    }

    // ---------------------------------------------------------------------
    // Keyboard and Edit menu in the editor
    // ---------------------------------------------------------------------

    /// ⌘C in the editor: the selected element, or the selected slide when
    /// the slide list was clicked last.
    pub fn editor_copy(&mut self) {
        match self.editor_target() {
            EditorTarget::Element(element) => self.clipboard = Some(Clipboard::Element(element)),
            EditorTarget::Slide(index) => self.copy_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    /// ⌘V in the editor: a copied element goes onto the current slide; a
    /// copied slide goes after the current slide.
    pub fn editor_paste(&mut self) {
        match self.clipboard.clone() {
            Some(Clipboard::Element(element)) => self.paste_element(element),
            Some(Clipboard::Slides(..)) => self.paste_slides_after(self.editor_current_slide()),
            None => {}
        }
    }

    /// ⌘D in the editor: duplicates the selected element, or the slide.
    pub fn editor_duplicate(&mut self) {
        match self.editor_target() {
            EditorTarget::Element(element) => self.paste_element(element),
            EditorTarget::Slide(index) => self.duplicate_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    /// Delete/Backspace in the editor: the selected element, or the slide.
    pub fn editor_delete(&mut self) {
        match self.editor_target() {
            EditorTarget::Element(_) => self.editor_delete_element(),
            EditorTarget::Slide(index) => self.delete_slides(&[index]),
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
    /// deck while one is open.
    pub fn undo(&mut self) {
        self.editor_end_typing();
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
        self.editor_end_typing();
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
    pub(super) fn mark_presentation_edited(&mut self) {
        self.unsaved = true;
        self.presentation_history.commit(&self.presentation);
    }

    /// The opened library deck changed: records it for undo and saves it.
    pub(super) fn save_viewed_deck(&mut self) {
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
            Some(database) => database.save_deck_slides(*id, deck.slide_size, &deck.slides),
            None => return,
        };
        match result {
            Ok(()) => self.refresh_decks(),
            Err(error) => super::show_error("Couldn't save the deck", &error.to_string()),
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

/// What happens to the live slide when the slides at `deleted` (sorted)
/// are deleted.
fn live_after_deleting(live: Option<usize>, deleted: &[usize]) -> LiveAfterRemoval {
    let Some(live) = live else {
        return LiveAfterRemoval::Unchanged;
    };
    if deleted.contains(&live) {
        return LiveAfterRemoval::Gone;
    }
    match deleted.iter().filter(|index| **index < live).count() {
        0 => LiveAfterRemoval::Unchanged,
        before => LiveAfterRemoval::Moved(live - before),
    }
}

/// What happens to the live slide when `count` slides are inserted so the
/// first becomes slide `first`.
fn live_after_inserting(live: Option<usize>, first: usize, count: usize) -> LiveAfterRemoval {
    match live {
        Some(live) if live >= first => LiveAfterRemoval::Moved(live + count),
        _ => LiveAfterRemoval::Unchanged,
    }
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
            Item::deck("A", vec![Slide::blank(size); 2]),
            Item::divider("Break", model::Color::WHITE),
            Item::deck("B", vec![Slide::blank(size); 3]),
        ];
        assert_eq!(locate_slide(&items, 0), Some((0, 0)));
        assert_eq!(locate_slide(&items, 1), Some((0, 1)));
        assert_eq!(locate_slide(&items, 2), Some((2, 0)));
        assert_eq!(locate_slide(&items, 4), Some((2, 2)));
        assert_eq!(locate_slide(&items, 5), None);
    }

    #[test]
    fn the_live_slide_follows_deleted_and_inserted_slides() {
        assert_eq!(live_after_deleting(None, &[1]), LiveAfterRemoval::Unchanged);
        assert_eq!(
            live_after_deleting(Some(5), &[1, 3]),
            LiveAfterRemoval::Moved(3)
        );
        assert_eq!(
            live_after_deleting(Some(3), &[1, 3]),
            LiveAfterRemoval::Gone
        );
        assert_eq!(
            live_after_deleting(Some(0), &[1, 3]),
            LiveAfterRemoval::Unchanged
        );
        assert_eq!(
            live_after_inserting(Some(4), 2, 3),
            LiveAfterRemoval::Moved(7)
        );
        assert_eq!(
            live_after_inserting(Some(1), 2, 3),
            LiveAfterRemoval::Unchanged
        );
    }

    #[test]
    fn pasted_elements_are_offset() {
        let element = Element::Rectangle(model::Rectangle::new_on(SlideSize::default()));
        let copy = offset_copy(&element);
        assert_eq!(copy.frame().x, element.frame().x + PASTE_OFFSET);
        assert_eq!(copy.frame().y, element.frame().y + PASTE_OFFSET);
    }
}
