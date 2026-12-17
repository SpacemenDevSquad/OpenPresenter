//! The sidebar's Playlist tab: every deck and divider of the open playlist,
//! in order. A click scrolls the grid to it without touching the live
//! slide; + adds a new deck or divider after the selected entry.
//!
//! Also the divider color picker, and the slide right-click menu actions.

use super::Controller;
use crate::PlaylistRow;
use model::{Color, Item, ItemKind, Slide};
use slint::{Model, ModelRc, VecModel};

/// Title of a new deck.
const NEW_DECK_TITLE: &str = "Untitled";

/// Text of a new divider (the rename dialog opens right away).
const NEW_DIVIDER_TITLE: &str = "Divider";

/// Color of a new divider: the logo violet.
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
    /// Set Label…: open the label dialog for it.
    SetLabel,
    /// Remove Label.
    RemoveLabel,
    /// Disable it (and the other selected slides), or enable them if it is
    /// disabled (ADR-0005).
    ToggleDisabled,
    /// Apply Theme…: give it (and the other selected slides) a theme's
    /// look, keeping only the text (ADR-0010).
    ApplyTheme,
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
            5 => Some(Self::SetLabel),
            6 => Some(Self::RemoveLabel),
            7 => Some(Self::ToggleDisabled),
            8 => Some(Self::ApplyTheme),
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
        // The Overlays tab has no slide list.
        if self.editing_overlays() {
            return;
        }
        let index = usize::try_from(index).ok();
        match (action, index) {
            (SlideAction::AddAfter, index) => self.add_slide_after(index),
            (SlideAction::PasteAfter, index) => self.paste_slides_after(index),
            (SlideAction::Duplicate, Some(index)) => self.duplicate_slides(&[index]),
            (SlideAction::Copy, Some(index)) => self.copy_slides(&[index]),
            (SlideAction::Delete, Some(index)) => self.delete_slides(&[index]),
            (SlideAction::SetLabel, Some(index)) => self.open_label_dialog(vec![index]),
            (SlideAction::RemoveLabel, Some(index)) => self.set_slide_labels(&[index], None),
            (SlideAction::ApplyTheme, Some(index)) => self.open_apply_theme_dialog(vec![index]),
            (SlideAction::ToggleDisabled, Some(index)) => {
                let disable = !self.shown_slide_disabled(index);
                self.set_slides_disabled(&[index], disable);
            }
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
        self.scroll_grid_to(item_index, None);
    }

    /// The + menu → New Deck: "Untitled" with one blank slide, after the selected
    /// entry (or at the end).
    pub fn new_deck(&mut self) {
        // New decks start with the defaults from Settings → Deck.
        let defaults = self.deck_defaults();
        let mut deck = Item::deck(
            NEW_DECK_TITLE,
            defaults.slide_size,
            vec![Slide::blank(defaults.slide_size)],
        );
        deck.fade_ms = Some(defaults.fade_ms);
        self.insert_item(deck);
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
        self.scroll_grid_to(at, None);
        at
    }

    /// Right-click → Duplicate on a deck in the Playlist tab: a copy right
    /// after it, titled `Title [1]` (or the next free number).
    pub fn duplicate_playlist_item(&mut self, item_index: usize) {
        let Some(item) = self.presentation.items.get(item_index) else {
            return;
        };
        let mut copy = item.clone();
        let items = &self.presentation.items;
        copy.title = model::duplicate_title(&item.title, |title| {
            let key = model::title_key(title);
            items
                .iter()
                .any(|item| model::title_key(&item.title) == key)
        });
        self.playlist_selected = Some(item_index);
        self.insert_item(copy);
    }

    /// An entry of the Playlist tab was dragged and dropped into `slot`
    /// (0 = before the first entry, the entry count = after the last). The
    /// live slide keeps showing the same slide.
    pub fn move_playlist_item(&mut self, from: usize, slot: usize) {
        let count = self.presentation.items.len();
        if from >= count || slot > count {
            return;
        }
        let to = if slot > from { slot - 1 } else { slot };
        if to == from {
            return;
        }
        // Where the live slide is: its deck and its place in that deck.
        let live = self
            .live
            .slide
            .and_then(|live| super::slides::locate_slide(&self.presentation.items, live));
        let item = self.presentation.items.remove(from);
        tracing::info!(title = %item.title, from, to, "moved in the playlist");
        self.presentation.items.insert(to, item);
        let live = match live {
            Some((item, offset)) => {
                let item = moved_index(item, from, to);
                let before: usize = self.presentation.items[..item]
                    .iter()
                    .map(|item| item.slides.len())
                    .sum();
                super::items::LiveAfterRemoval::Moved(before + offset)
            }
            None => super::items::LiveAfterRemoval::Unchanged,
        };
        self.playlist_selected = Some(to);
        self.mark_presentation_edited();
        self.send_with_live(live);
        self.presentation_changed();
    }

    /// Change Color… on a divider: the picker opens with its color.
    pub fn change_divider_color(&mut self, item_index: usize) {
        self.divider_color_done();
        if let (Some(color), Some(ui)) = (self.divider_color(item_index), self.ui.upgrade()) {
            self.divider_edit = Some((item_index, color));
            ui.set_divider_color(super::editor::to_slint_color(color));
            ui.set_divider_hex(color.to_hex().into());
        }
    }

    /// The picker was moved.
    pub fn divider_color_picked(&mut self, color: slint::Color) {
        let color = Color::rgba(color.red(), color.green(), color.blue(), 0xFF);
        self.try_divider_color(color);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_divider_hex(color.to_hex().into());
        }
    }

    /// The hex box changed: applied once it's a whole color. A divider is
    /// never see-through.
    pub fn divider_hex_typed(&mut self, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.try_divider_color(Color {
                alpha: 0xFF,
                ..color
            });
        }
    }

    /// Shows the divider in a new color at once. Only its own rows change:
    /// saving, undo and the output wait until the picker closes.
    fn try_divider_color(&mut self, color: Color) {
        let Some((item_index, _)) = self.divider_edit else {
            return;
        };
        let (Some(_), Some(ui)) = (self.divider_color(item_index), self.ui.upgrade()) else {
            return;
        };
        self.presentation.items[item_index].kind = ItemKind::Divider { color };
        let color = super::editor::to_slint_color(color);
        ui.set_divider_color(color);
        let rows = ui.get_playlist();
        if let Some(row) = rows.row_data(item_index) {
            rows.set_row_data(item_index, PlaylistRow { color, ..row });
        }
        // An opened library deck is shown instead of the playlist.
        if self.viewing.is_none() {
            let items = ui.get_items();
            if let Some(item) = items.row_data(item_index) {
                items.set_row_data(item_index, crate::ui::ItemData { color, ..item });
            }
            if let Some(shown) = self.shown_items.get_mut(item_index) {
                shown.kind = self.presentation.items[item_index].kind;
            }
            self.show_reflow();
        }
    }

    /// The picker closed: the new color is kept, as one undo step.
    pub fn divider_color_done(&mut self) {
        let Some((item_index, before)) = self.divider_edit.take() else {
            return;
        };
        if self
            .divider_color(item_index)
            .is_some_and(|color| color != before)
        {
            self.mark_presentation_edited();
            self.send_presentation(true);
            self.presentation_changed();
        }
    }

    /// The color of entry `item_index`, if it is a divider.
    fn divider_color(&self, item_index: usize) -> Option<Color> {
        match self.presentation.items.get(item_index)?.kind {
            ItemKind::Divider { color } => Some(color),
            ItemKind::Deck => None,
        }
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

    /// Scrolls the grid so item `item_index` is at the top. With
    /// `slide_position` (a slide of that item, counted from 0), it scrolls
    /// further if needed so that slide's row is in view too: a long deck
    /// scrolls along as its slides go live. Done a moment later, so a grid
    /// that was just rebuilt has laid itself out.
    pub(super) fn scroll_grid_to(&self, item_index: usize, slide_position: Option<usize>) {
        let ui = self.ui.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
            if let Some(ui) = ui.upgrade() {
                ui.set_scroll_item(item_index as i32);
                ui.set_scroll_position(slide_position.map_or(-1, |position| position as i32));
                ui.set_scroll_serial(ui.get_scroll_serial().wrapping_add(1));
            }
        });
    }
}

/// Where entry `index` ends up when the entry at `from` moves to `to`.
fn moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < to && index > from && index <= to {
        index - 1
    } else if to < from && index >= to && index < from {
        index + 1
    } else {
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_an_entry_shifts_the_ones_between() {
        // 0 1 2 3 4, moving 1 to 3: 0 2 3 1 4.
        let order: Vec<usize> = (0..5).map(|index| moved_index(index, 1, 3)).collect();
        assert_eq!(order, [0, 3, 1, 2, 4]);
        // Moving 3 to 0: 3 0 1 2 4.
        let order: Vec<usize> = (0..5).map(|index| moved_index(index, 3, 0)).collect();
        assert_eq!(order, [1, 2, 3, 0, 4]);
    }

    #[test]
    fn slide_actions_match_the_menu() {
        assert_eq!(SlideAction::from_index(0), Some(SlideAction::AddAfter));
        assert_eq!(SlideAction::from_index(4), Some(SlideAction::Delete));
        assert_eq!(SlideAction::from_index(5), Some(SlideAction::SetLabel));
        assert_eq!(SlideAction::from_index(6), Some(SlideAction::RemoveLabel));
        assert_eq!(
            SlideAction::from_index(7),
            Some(SlideAction::ToggleDisabled)
        );
        assert_eq!(SlideAction::from_index(8), Some(SlideAction::ApplyTheme));
        assert_eq!(SlideAction::from_index(9), None);
    }
}
