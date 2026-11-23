//! The ⋯ menu next to each presentation item on the Show tab: Rename,
//! Add to library (in `library`) and Remove from presentation.

use super::Controller;
use super::library::Pending;

impl Controller {
    /// ⋯ → Rename…: asks for the item's new title.
    pub fn rename_item(&mut self, item_index: usize) {
        let Some(item) = self.presentation.items.get(item_index) else {
            return;
        };
        let title = item.title.clone();
        self.dialog = Some(Pending::RenameItem(item_index));
        if let Some(ui) = self.ui.upgrade() {
            ui.set_name_dialog_title(format!("Rename “{title}”").into());
            ui.set_name_dialog_value(title.into());
            ui.set_name_dialog_open(true);
        }
    }

    /// The rename dialog was answered with `title`.
    pub(super) fn apply_item_rename(&mut self, item_index: usize, title: &str) {
        let title = title.trim();
        let Some(item) = self.presentation.items.get_mut(item_index) else {
            return;
        };
        if title.is_empty() || item.title == title {
            return;
        }
        item.title = title.to_string();
        self.mark_presentation_edited();
        self.send_presentation(true);
        self.presentation_changed();
    }

    /// ⋯ → Remove from Presentation: asks first (Undo can also bring it
    /// back).
    pub fn remove_item(&mut self, item_index: usize) {
        let Some(item) = self.presentation.items.get(item_index) else {
            return;
        };
        let title = item.title.clone();
        let slides = item.slides.len();
        self.open_confirm_dialog(
            &format!("Remove “{title}” from the presentation?"),
            &format!(
                "Its {} are removed from this presentation. The library isn't changed.",
                super::library::plural(slides as u32, "slide")
            ),
            "Remove",
            Pending::RemoveItem(item_index),
        );
    }

    /// The remove dialog was confirmed.
    ///
    /// Slides are numbered across the whole presentation, so removing an
    /// item renumbers the slides after it. If the live slide is one of
    /// them, the output is told its new number. If it was in the removed
    /// item, nothing stays live.
    pub(super) fn apply_item_removal(&mut self, item_index: usize) {
        if item_index >= self.presentation.items.len() {
            return;
        }
        let start: usize = self.presentation.items[..item_index]
            .iter()
            .map(|item| item.slides.len())
            .sum();
        let removed = self.presentation.items.remove(item_index);
        tracing::info!(title = %removed.title, "removed an item from the presentation");
        self.mark_presentation_edited();
        self.playlist_selected = self
            .playlist_selected
            .filter(|selected| *selected < self.presentation.items.len());
        self.send_with_live(live_after_removal(
            self.live.slide,
            start,
            removed.slides.len(),
        ));
        self.presentation_changed();
    }

    /// Sends the edited presentation to the output, keeping the live slide
    /// on the same slide when slides before it were added or removed.
    pub(super) fn send_with_live(&mut self, live: LiveAfterRemoval) {
        match live {
            LiveAfterRemoval::Gone => self.send_presentation(false),
            LiveAfterRemoval::Moved(index) => {
                self.send_presentation(true);
                self.link.send(protocol::Command::GoToSlide { index });
                // Going to a slide turns clear and black off; keep them.
                if self.live.clear {
                    self.link.send(protocol::Command::SetClear { on: true });
                }
                if self.live.black {
                    self.link.send(protocol::Command::SetBlack { on: true });
                }
            }
            LiveAfterRemoval::Unchanged => self.send_presentation(true),
        }
    }
}

/// What happens to the live slide when `count` slides starting at slide
/// `start` are removed.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum LiveAfterRemoval {
    /// Nothing was live, or the live slide comes before the removed ones.
    Unchanged,
    /// The live slide was removed.
    Gone,
    /// The live slide comes after the removed ones: its new number.
    Moved(usize),
}

pub(super) fn live_after_removal(
    live: Option<usize>,
    start: usize,
    count: usize,
) -> LiveAfterRemoval {
    match live {
        Some(live) if live >= start + count => LiveAfterRemoval::Moved(live - count),
        Some(live) if live >= start => LiveAfterRemoval::Gone,
        _ => LiveAfterRemoval::Unchanged,
    }
}

/// What happens to the live slide when a slide is inserted so that it
/// becomes slide `index`.
pub(super) fn live_after_insertion(live: Option<usize>, index: usize) -> LiveAfterRemoval {
    match live {
        Some(live) if live >= index => LiveAfterRemoval::Moved(live + 1),
        _ => LiveAfterRemoval::Unchanged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserting_a_slide_renumbers_the_live_slide() {
        assert_eq!(live_after_insertion(None, 2), LiveAfterRemoval::Unchanged);
        assert_eq!(
            live_after_insertion(Some(1), 2),
            LiveAfterRemoval::Unchanged
        );
        assert_eq!(live_after_insertion(Some(2), 2), LiveAfterRemoval::Moved(3));
        assert_eq!(live_after_insertion(Some(5), 2), LiveAfterRemoval::Moved(6));
    }

    #[test]
    fn removing_an_item_renumbers_the_live_slide() {
        // Slides 3, 4 and 5 are removed.
        assert_eq!(live_after_removal(None, 3, 3), LiveAfterRemoval::Unchanged);
        assert_eq!(
            live_after_removal(Some(2), 3, 3),
            LiveAfterRemoval::Unchanged
        );
        assert_eq!(live_after_removal(Some(3), 3, 3), LiveAfterRemoval::Gone);
        assert_eq!(live_after_removal(Some(5), 3, 3), LiveAfterRemoval::Gone);
        assert_eq!(
            live_after_removal(Some(6), 3, 3),
            LiveAfterRemoval::Moved(3)
        );
        // An empty item: nothing to renumber except what comes after.
        assert_eq!(
            live_after_removal(Some(3), 3, 0),
            LiveAfterRemoval::Moved(3)
        );
    }
}
