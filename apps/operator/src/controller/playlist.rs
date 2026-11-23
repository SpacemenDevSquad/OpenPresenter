//! The sidebar's Playlist tab: every deck and divider of the open playlist,
//! in order. A click scrolls the grid to it without touching the live
//! slide; + adds a new deck or divider after the selected entry.
//!
//! Also the divider colour dialog, and the slide right-click menu actions.

use super::Controller;
use crate::PlaylistRow;
use model::{Color, Item, ItemKind, Slide};
use slint::{ModelRc, VecModel};

/// Title of a new deck.
const NEW_DECK_TITLE: &str = "Untitled";

/// Text of a new divider (the rename dialog opens right away).
const NEW_DIVIDER_TITLE: &str = "Divider";

/// Colour of a new divider: the logo violet.
const NEW_DIVIDER_COLOR: Color = Color::rgb(0x8B, 0x5C, 0xF6);

/// A slide right-click menu action (see `SlideMenu` in `ui/slides.slint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideAction {
    /// Add a blank slide after it.
    AddAfter,
    /// Duplicate it.
    Duplicate,
    /// Copy it.
    Copy,
    /// Paste the copied slide after it.
    PasteAfter,
    /// Delete it.
    Delete,
}

impl SlideAction {
    /// From the UI's number.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::AddAfter),
            1 => Some(Self::Duplicate),
            2 => Some(Self::Copy),
            3 => Some(Self::PasteAfter),
            4 => Some(Self::Delete),
            _ => None,
        }
    }
}

impl Controller {
    /// A slide's right-click menu in the Show grid: acts on the selected
    /// slides if the clicked one is selected, otherwise on that slide.
    pub fn slide_action(&mut self, action: SlideAction, index: i32) {
        self.slide_menu_action(action, usize::try_from(index).ok());
    }

    /// A slide's right-click menu in the editor's list, or its + (with no
    /// slide: `index` is negative). Acts on that one slide.
    pub fn editor_slide_action(&mut self, action: SlideAction, index: i32) {
        let index = usize::try_from(index).ok();
        match (action, index) {
            (SlideAction::AddAfter, index) => self.add_slide_after(index),
            (SlideAction::PasteAfter, index) => self.paste_slides_after(index),
            (SlideAction::Duplicate, Some(index)) => self.duplicate_slides(&[index]),
            (SlideAction::Copy, Some(index)) => self.copy_slides(&[index]),
            (SlideAction::Delete, Some(index)) => self.delete_slides(&[index]),
            _ => {}
        }
    }

    /// An entry of the Playlist tab was clicked: select it and scroll the
    /// grid to it. The live slide stays as it is.
    pub fn playlist_clicked(&mut self, item_index: usize) {
        if item_index >= self.presentation.items.len() {
            return;
        }
        self.playlist_selected = Some(item_index);
        if self.viewing.is_some() {
            // Show the playlist again; the grid is rebuilt.
            self.viewing = None;
            self.show_grid();
        }
        self.show_playlist();
        self.scroll_to_item(item_index);
    }

    /// The + menu → New Deck: "Untitled" with one blank slide, after the selected
    /// entry (or at the end).
    pub fn new_deck(&mut self) {
        let slide = Slide::blank(self.presentation.slide_size);
        self.insert_item(Item::deck(NEW_DECK_TITLE, vec![slide]));
    }

    /// The + menu → New Divider: after the selected entry, then asks for its
    /// text.
    pub fn new_divider(&mut self) {
        let index = self.insert_item(Item::divider(NEW_DIVIDER_TITLE, NEW_DIVIDER_COLOR));
        self.rename_item(index);
    }

    /// Inserts `item` after the selected entry (or at the end), selects it
    /// and scrolls to it. Returns where it went.
    fn insert_item(&mut self, item: Item) -> usize {
        if self.viewing.is_some() {
            self.viewing = None;
        }
        let items = &mut self.presentation.items;
        let at = self
            .playlist_selected
            .map_or(items.len(), |selected| (selected + 1).min(items.len()));
        let slides_before: usize = items[..at].iter().map(|item| item.slides.len()).sum();
        let slide_count = item.slides.len();
        tracing::info!(title = %item.title, "added to the playlist");
        items.insert(at, item);
        self.playlist_selected = Some(at);
        self.mark_presentation_edited();
        // Slides after the new ones are renumbered.
        let live = match self.live.slide {
            Some(live) if live >= slides_before && slide_count > 0 => {
                super::items::LiveAfterRemoval::Moved(live + slide_count)
            }
            _ => super::items::LiveAfterRemoval::Unchanged,
        };
        self.send_with_live(live);
        self.presentation_changed();
        self.scroll_to_item(at);
        at
    }

    /// ⋯ → Change Colour… on a divider.
    pub fn change_divider_color(&mut self, item_index: usize) {
        let Some(ItemKind::Divider { color }) = self
            .presentation
            .items
            .get(item_index)
            .map(|item| item.kind)
        else {
            return;
        };
        self.divider_edit = Some((item_index, color));
        self.show_divider_dialog(true);
    }

    /// A colour was picked on the divider dialog's wheel.
    pub fn divider_color_picked(&mut self, color: slint::Color) {
        if let Some((_, chosen)) = &mut self.divider_edit {
            *chosen = Color::rgba(color.red(), color.green(), color.blue(), color.alpha());
            self.show_divider_dialog(true);
        }
    }

    /// The divider dialog's hex box changed: applied once it's a whole
    /// colour.
    pub fn divider_hex_typed(&mut self, hex: &str) {
        if let (Some((_, chosen)), Some(color)) = (&mut self.divider_edit, Color::from_hex(hex)) {
            *chosen = color;
            if let Some(ui) = self.ui.upgrade() {
                ui.set_divider_color(super::editor::to_slint_color(color));
            }
        }
    }

    /// The divider dialog's OK (true) or Cancel (false).
    pub fn divider_dialog_answer(&mut self, ok: bool) {
        let edit = self.divider_edit.take();
        self.show_divider_dialog(false);
        let Some((item_index, color)) = edit.filter(|_| ok) else {
            return;
        };
        if let Some(item) = self.presentation.items.get_mut(item_index)
            && item.is_divider()
        {
            item.kind = ItemKind::Divider { color };
            self.mark_presentation_edited();
            self.send_presentation(true);
            self.presentation_changed();
        }
    }

    fn show_divider_dialog(&self, open: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        if let Some((_, color)) = self.divider_edit {
            ui.set_divider_color(super::editor::to_slint_color(color));
            ui.set_divider_hex(color.to_hex().into());
        }
        ui.set_divider_dialog_open(open);
    }

    /// Fills the Playlist tab.
    pub(super) fn show_playlist(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.playlist_selected = self
            .playlist_selected
            .filter(|selected| *selected < self.presentation.items.len());
        let rows: Vec<PlaylistRow> = self
            .presentation
            .items
            .iter()
            .map(|item| match item.kind {
                ItemKind::Divider { color } => PlaylistRow {
                    title: item.title.clone().into(),
                    details: Default::default(),
                    divider: true,
                    color: super::editor::to_slint_color(color),
                },
                ItemKind::Deck => PlaylistRow {
                    title: item.title.clone().into(),
                    details: super::library::plural(item.slides.len() as u32, "slide").into(),
                    divider: false,
                    color: Default::default(),
                },
            })
            .collect();
        ui.set_playlist(ModelRc::new(VecModel::from(rows)));
        ui.set_playlist_selected(self.playlist_selected.map_or(-1, |index| index as i32));
    }

    /// Scrolls the grid so item `item_index` is at the top. Done a moment
    /// later, so a grid that was just rebuilt has laid itself out.
    fn scroll_to_item(&self, item_index: usize) {
        let ui = self.ui.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
            if let Some(ui) = ui.upgrade() {
                ui.set_scroll_item(item_index as i32);
                ui.set_scroll_serial(ui.get_scroll_serial().wrapping_add(1));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_actions_match_the_menu() {
        assert_eq!(SlideAction::from_index(0), Some(SlideAction::AddAfter));
        assert_eq!(SlideAction::from_index(4), Some(SlideAction::Delete));
        assert_eq!(SlideAction::from_index(5), None);
    }
}
