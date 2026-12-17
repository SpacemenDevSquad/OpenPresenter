//! Adding, disabling, moving and deleting slides.

use crate::controller::Controller;
use crate::controller::playlist::items::LiveAfterRemoval;
use model::{Slide, SlideSize};

impl Controller {
    /// Disables (or enables) the slides at `indices` of what the grid shows
    /// (ADR-0005), and saves. A live slide that gets disabled stays on
    /// screen until the next move.
    pub(crate) fn set_slides_disabled(&mut self, indices: &[usize], disabled: bool) {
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
    pub(crate) fn shown_slide_disabled(&self, index: usize) -> bool {
        self.shown_items
            .iter()
            .flat_map(|item| &item.slides)
            .nth(index)
            .is_some_and(|slide| slide.disabled)
    }

    /// A slide's right-click menu (grid or editor list), or the editor's +.
    pub(crate) fn slide_menu_action(
        &mut self,
        action: crate::controller::SlideAction,
        index: Option<usize>,
    ) {
        use crate::controller::SlideAction;
        let targets = index.map(|index| self.targets(index)).unwrap_or_default();
        match action {
            SlideAction::AddAfter => self.add_slide_after(targets.last().copied().or(index)),
            SlideAction::PasteAfter => self.paste_slides_after(targets.last().copied().or(index)),
            SlideAction::Duplicate => self.duplicate_slides(&targets),
            SlideAction::Copy => self.copy_slides(&targets),
            SlideAction::Delete => self.delete_slides(&targets),
            SlideAction::NewLabel => self.open_new_label(targets),
            SlideAction::RecentLabel(place) => self.set_recent_label(&targets, place),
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
    pub(crate) fn insert_slides(&mut self, after: Option<usize>, slides: Vec<(Slide, SlideSize)>) {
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
    pub(crate) fn slides_changed(&mut self, live: LiveAfterRemoval, select: Option<usize>) {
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
    pub(crate) fn slides_at(&self, indices: &[usize]) -> Vec<(Slide, SlideSize)> {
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
}

/// The item and slide within it for slide number `index` across `items`.
pub(crate) fn locate_slide(items: &[model::Item], mut index: usize) -> Option<(usize, usize)> {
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
pub(crate) fn plan_slide_move(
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

#[cfg(test)]
#[path = "../../../../tests/unit/controller/show/slides/changes.rs"]
mod tests;
