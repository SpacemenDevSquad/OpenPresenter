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
    /// Whole slides, in order, each with the size it was made for (its
    /// deck's).
    Slides(Vec<(Slide, SlideSize)>),
    /// Elements of a slide, back to front.
    Elements(Vec<Element>),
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
            // A disabled slide never goes live (ADR-0005).
            if !self.shown_slide_disabled(index) {
                self.go_to(index);
            }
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

    /// Disables (or enables) the slides at `indices` of what the grid shows
    /// (ADR-0005), and saves. A live slide that gets disabled stays on
    /// screen until the next move.
    pub(super) fn set_slides_disabled(&mut self, indices: &[usize], disabled: bool) {
        let mut changed = false;
        for &index in indices {
            if let Some(slide) = self.shown_slide_mut(index)
                && slide.disabled != disabled
            {
                slide.disabled = disabled;
                changed = true;
            }
        }
        if !changed {
            return;
        }
        tracing::info!(
            count = indices.len(),
            disabled,
            "slides disabled or enabled"
        );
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
    }

    /// Whether slide `index` of what the grid shows is disabled.
    pub(super) fn shown_slide_disabled(&self, index: usize) -> bool {
        self.shown_items
            .iter()
            .flat_map(|item| &item.slides)
            .nth(index)
            .is_some_and(|slide| slide.disabled)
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
        if let Some(ui) = self.ui.upgrade() {
            // The right-click menu says "Slides" when several are selected.
            ui.set_selected_slide_count(
                i32::try_from(self.slide_selection.len()).unwrap_or(i32::MAX),
            );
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

    /// ⌘X in the Show tab: copies the selected slides, then deletes them.
    pub fn show_cut(&mut self) {
        self.show_copy();
        self.show_delete();
    }

    /// The Edit menu: 0 undo, 1 redo, 2 cut, 3 copy, 4 paste, 5 duplicate,
    /// 6 delete, on the open tab (`tab`: 0 Show, 1 Edit; Settings has
    /// nothing to cut or paste).
    pub fn edit_command(&mut self, tab: i32, command: i32) {
        /// The Macros tab's number (ADR-0014).
        const MACROS_TAB: i32 = 4;
        match (command, tab) {
            // The Macros tab undoes the open macro's blocks (ADR-0014), not
            // the playlist out of sight.
            (0, MACROS_TAB) => self.macros_undo(),
            (1, MACROS_TAB) => self.macros_redo(),
            (0, _) => self.undo(),
            (1, _) => self.redo(),
            (2, MACROS_TAB) => self.macros_cut_blocks(),
            (3, MACROS_TAB) => self.macros_copy_blocks(),
            (4, MACROS_TAB) => self.macros_paste_blocks(),
            (5, MACROS_TAB) => self.macros_duplicate_blocks(),
            (6, MACROS_TAB) => self.macros_delete_blocks(),
            (2, 0) => self.show_cut(),
            (3, 0) => self.show_copy(),
            (4, 0) => self.show_paste(),
            (5, 0) => self.show_duplicate(),
            (6, 0) => self.show_delete(),
            // The Edit and Overlays tabs share the editor.
            (2, 1 | 2) => self.editor_cut(),
            (3, 1 | 2) => self.editor_copy(),
            (4, 1 | 2) => self.editor_paste(),
            (5, 1 | 2) => self.editor_duplicate(),
            (6, 1 | 2) => self.editor_delete(),
            _ => {}
        }
    }

    /// ⌘A in the Show tab: selects every slide shown (the playlist's, or
    /// the open library deck's).
    pub fn show_select_all(&mut self) {
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.slide_selection = (0..count).collect();
        self.show_slide_selection();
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
            SlideAction::SetLabel => self.open_label_dialog(targets),
            SlideAction::RemoveLabel => self.set_slide_labels(&targets, None),
            SlideAction::ApplyTheme => self.open_apply_theme_dialog(targets),
            SlideAction::ToggleDisabled => {
                // The right-clicked slide decides: enable all if it is
                // disabled, otherwise disable all.
                let disable = !index.is_some_and(|index| self.shown_slide_disabled(index));
                self.set_slides_disabled(&targets, disable);
            }
        }
    }

    /// Adds a blank slide after slide `index` (in the same deck), or at the
    /// end of the first deck with `None`.
    pub fn add_slide_after(&mut self, index: Option<usize>) {
        let size = match index {
            Some(index) => self.slide_size_at(index),
            None => match &self.viewing {
                Some((_, deck)) => deck.slide_size,
                None => self
                    .presentation
                    .items
                    .iter()
                    .find(|item| !item.is_divider())
                    .map(|item| item.slide_size)
                    .unwrap_or_default(),
            },
        };
        self.insert_slides(index, vec![(Slide::blank(size), size)]);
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
            self.clipboard = Some(Clipboard::Slides(slides));
        }
    }

    /// Pastes the copied slides after slide `index` (scaled to that deck's
    /// slide size). Does nothing if what was copied is an element.
    pub fn paste_slides_after(&mut self, index: Option<usize>) {
        if let Some(Clipboard::Slides(slides)) = self.clipboard.clone() {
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

    /// Inserts `slides` (each with the size it was made for) after slide
    /// `after`, or at the end of the first deck when `after` is `None`,
    /// scaled to that deck's slide size. They become the selection.
    pub(super) fn insert_slides(&mut self, after: Option<usize>, slides: Vec<(Slide, SlideSize)>) {
        if slides.is_empty() {
            return;
        }
        self.editor_end_typing();
        let count = slides.len();
        let fit = |to: SlideSize| move |(slide, from): (Slide, SlideSize)| slide.scaled(from, to);
        let first = match &mut self.viewing {
            Some((_, deck)) => {
                let at = after.map_or(deck.slides.len(), |index| {
                    (index + 1).min(deck.slides.len())
                });
                let slides: Vec<Slide> = slides.into_iter().map(fit(deck.slide_size)).collect();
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
                let slides: Vec<Slide> = slides
                    .into_iter()
                    .map(fit(items[item].slide_size))
                    .collect();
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

    /// Slides were dragged and dropped into deck `target` (of what the grid
    /// shows) before its slide `slot` (counted before the move; its slide
    /// count = at the end). In the Show grid (`with_selection`), dragging a
    /// selected slide moves every selected slide, in order; otherwise just
    /// the dragged one. Slides moved to a deck of another size are scaled
    /// to it, as when pasting. The live slide keeps showing.
    pub fn move_slides(
        &mut self,
        dragged: usize,
        target: usize,
        slot: usize,
        with_selection: bool,
    ) {
        let moving = if with_selection && self.slide_selection.contains(&dragged) {
            self.slide_selection.clone()
        } else {
            vec![dragged]
        };
        let lengths: Vec<usize> = match &self.viewing {
            Some((_, deck)) => vec![deck.slides.len()],
            None => {
                if self
                    .presentation
                    .items
                    .get(target)
                    .is_none_or(|item| item.is_divider())
                {
                    return;
                }
                self.presentation
                    .items
                    .iter()
                    .map(|item| item.slides.len())
                    .collect()
            }
        };
        let Some(plan) = plan_slide_move(&lengths, &moving, target, slot) else {
            return;
        };
        self.editor_end_typing();
        // Every slide by its old number, with the size it was made for.
        let old = self.slides_at(&(0..lengths.iter().sum()).collect::<Vec<_>>());
        match &mut self.viewing {
            Some((_, deck)) => {
                deck.slides = plan[0]
                    .iter()
                    .map(|&number| old[number].0.clone())
                    .collect();
            }
            None => {
                for (item, order) in self.presentation.items.iter_mut().zip(&plan) {
                    let size = item.slide_size;
                    item.slides = order
                        .iter()
                        .map(|&number| old[number].0.scaled(old[number].1, size))
                        .collect();
                }
            }
        }
        let new_order: Vec<usize> = plan.concat();
        let new_number = |old: usize| new_order.iter().position(|number| *number == old);
        let live = match self.live.slide.and_then(new_number) {
            Some(live) if Some(live) != self.live.slide => LiveAfterRemoval::Moved(live),
            _ => LiveAfterRemoval::Unchanged,
        };
        let mut moved: Vec<usize> = moving.iter().filter_map(|&old| new_number(old)).collect();
        moved.sort_unstable();
        let dragged = new_number(dragged);
        tracing::info!(count = moved.len(), "moved slides");
        if with_selection {
            self.slide_selection = moved;
            self.selection_anchor = dragged;
        }
        self.slides_changed(live, dragged);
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

    /// Copies of the slides at `indices` of what the grid shows, in order,
    /// each with its deck's slide size.
    fn slides_at(&self, indices: &[usize]) -> Vec<(Slide, SlideSize)> {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        indices
            .into_iter()
            .filter_map(|index| match &self.viewing {
                Some((_, deck)) => deck
                    .slides
                    .get(index)
                    .map(|slide| (slide.clone(), deck.slide_size)),
                None => self
                    .presentation
                    .slides_with_decks()
                    .nth(index)
                    .map(|(slide, deck)| (slide.clone(), deck.slide_size)),
            })
            .collect()
    }

    // ---------------------------------------------------------------------
    // Keyboard and Edit menu in the editor
    // ---------------------------------------------------------------------

    /// ⌘X in the editor: copies the selected elements (or slide), then
    /// deletes them.
    pub fn editor_cut(&mut self) {
        self.editor_copy();
        self.editor_delete();
    }

    /// ⌘C in the editor: the selected element, or the selected slide when
    /// the slide list was clicked last.
    pub fn editor_copy(&mut self) {
        match self.editor_target() {
            EditorTarget::Elements(elements) => {
                self.clipboard = Some(Clipboard::Elements(elements))
            }
            EditorTarget::Slide(index) => self.copy_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    /// ⌘V in the editor: a copied element goes onto the current slide; a
    /// copied slide goes after the current slide.
    pub fn editor_paste(&mut self) {
        match self.clipboard.clone() {
            Some(Clipboard::Elements(elements)) => self.paste_elements(elements),
            // A prop or theme is one slide: copied slides don't go into it.
            Some(Clipboard::Slides(..)) if self.editing_overlays() => {}
            Some(Clipboard::Slides(..)) => self.paste_slides_after(self.editor_current_slide()),
            None => {}
        }
    }

    /// ⌘D in the editor: duplicates the selected element, or the slide.
    pub fn editor_duplicate(&mut self) {
        match self.editor_target() {
            EditorTarget::Elements(elements) => self.paste_elements(elements),
            EditorTarget::Slide(index) => self.duplicate_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    /// Delete/Backspace in the editor: the selected element, or the slide.
    pub fn editor_delete(&mut self) {
        match self.editor_target() {
            EditorTarget::Elements(_) => self.editor_delete_element(),
            EditorTarget::Slide(index) => self.delete_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    fn editor_target(&self) -> EditorTarget {
        let slides_focused = self.ui.upgrade().is_some_and(|ui| {
            slint::ComponentHandle::global::<crate::Editor>(&ui).get_slides_focused()
        });
        let elements = self.editor_selected_elements();
        // A prop or theme is one slide: shortcuts act on its elements only.
        if self.editing_overlays() {
            return if elements.is_empty() {
                EditorTarget::Nothing
            } else {
                EditorTarget::Elements(elements)
            };
        }
        if !slides_focused && !elements.is_empty() {
            return EditorTarget::Elements(elements);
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
            Some(database) => database.save_deck(*id, deck),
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
    Elements(Vec<Element>),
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

/// Where every slide ends up when the slides `moving` (numbered across all
/// decks, whose slide counts are `lengths`) are dropped into deck `target`
/// before its slide `slot` (counted before the move). Returns each deck's
/// slides as their old numbers, in the new order, or `None` when the drop
/// is outside the decks or changes nothing.
pub(super) fn plan_slide_move(
    lengths: &[usize],
    moving: &[usize],
    target: usize,
    slot: usize,
) -> Option<Vec<Vec<usize>>> {
    let total: usize = lengths.iter().sum();
    let mut moving = moving.to_vec();
    moving.sort_unstable();
    moving.dedup();
    if target >= lengths.len()
        || slot > lengths[target]
        || moving.is_empty()
        || moving.iter().any(|number| *number >= total)
    {
        return None;
    }
    let mut decks = Vec::with_capacity(lengths.len());
    let mut next = 0;
    for length in lengths {
        decks.push((next..next + length).collect::<Vec<_>>());
        next += length;
    }
    let target_start: usize = lengths[..target].iter().sum();
    // Moved slides that were before the slot no longer push it along.
    let before_slot = moving
        .iter()
        .filter(|number| (target_start..target_start + slot).contains(*number))
        .count();
    for deck in &mut decks {
        deck.retain(|number| !moving.contains(number));
    }
    let at = slot - before_slot;
    decks[target].splice(at..at, moving);
    let unchanged = decks.iter().flatten().copied().eq(0..total)
        && decks.iter().map(Vec::len).eq(lengths.iter().copied());
    (!unchanged).then_some(decks)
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
            Item::deck("A", size, vec![Slide::blank(size); 2]),
            Item::divider("Break", model::Color::WHITE),
            Item::deck("B", size, vec![Slide::blank(size); 3]),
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
    fn dragged_slides_move_within_a_deck() {
        // One deck of five: move slide 1 to the end, and slide 3 to the start.
        assert_eq!(
            plan_slide_move(&[5], &[1], 0, 5),
            Some(vec![vec![0, 2, 3, 4, 1]])
        );
        assert_eq!(
            plan_slide_move(&[5], &[3], 0, 0),
            Some(vec![vec![3, 0, 1, 2, 4]])
        );
        // Several selected slides keep their order and land together.
        assert_eq!(
            plan_slide_move(&[5], &[4, 0], 0, 2),
            Some(vec![vec![1, 0, 4, 2, 3]])
        );
    }

    #[test]
    fn dragged_slides_move_across_decks_and_past_dividers() {
        // Decks of 2 and 3 with a divider (no slides) between them.
        assert_eq!(
            plan_slide_move(&[2, 0, 3], &[0], 2, 1),
            Some(vec![vec![1], vec![], vec![2, 0, 3, 4]])
        );
        assert_eq!(
            plan_slide_move(&[2, 0, 3], &[3, 4], 0, 0),
            Some(vec![vec![3, 4, 0, 1], vec![], vec![2]])
        );
        // The last slide of a deck to the start of the next: the order
        // across the playlist is the same, but the decks changed.
        assert_eq!(
            plan_slide_move(&[2, 3], &[1], 1, 0),
            Some(vec![vec![0], vec![1, 2, 3, 4]])
        );
    }

    #[test]
    fn a_drop_that_changes_nothing_or_misses_is_ignored() {
        // Dropped just before or after itself.
        assert_eq!(plan_slide_move(&[5], &[2], 0, 2), None);
        assert_eq!(plan_slide_move(&[5], &[2], 0, 3), None);
        // Outside the decks, or slides that don't exist.
        assert_eq!(plan_slide_move(&[5], &[2], 1, 0), None);
        assert_eq!(plan_slide_move(&[5], &[2], 0, 6), None);
        assert_eq!(plan_slide_move(&[5], &[9], 0, 0), None);
        assert_eq!(plan_slide_move(&[5], &[], 0, 0), None);
    }

    #[test]
    fn pasted_elements_are_offset() {
        let element = Element::Rectangle(model::Rectangle::new_on(SlideSize::default()));
        let copy = offset_copy(&element);
        assert_eq!(copy.frame().x, element.frame().x + PASTE_OFFSET);
        assert_eq!(copy.frame().y, element.frame().y + PASTE_OFFSET);
    }
}
