//! The sidebar's Playlist and Reflow tabs.

use super::place;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let playlist = ui.global::<ui::Playlist>();
    playlist.on_duplicate(|index| with_controller(|c| c.duplicate_playlist_item(place(index))));
    playlist
        .on_add_item_to_library(|index| with_controller(|c| c.add_item_to_library(place(index))));
    playlist.on_rename_item(|index| with_controller(|c| c.rename_item(place(index))));
    playlist.on_remove_item(|index| with_controller(|c| c.remove_item(place(index))));
    playlist.on_clicked(|index| with_controller(|c| c.playlist_clicked(place(index))));
    playlist.on_new_deck(|| with_controller(|c| c.new_deck()));
    playlist.on_rename(|index, title| with_controller(|c| c.rename_item_to(place(index), &title)));
    playlist
        .on_move(|from, slot| with_controller(|c| c.move_playlist_item(place(from), place(slot))));
    playlist.on_new_divider(|| with_controller(|c| c.new_divider()));
    playlist
        .on_change_divider_color(|index| with_controller(|c| c.change_divider_color(place(index))));
    playlist.on_divider_color_picked(|color| with_controller(|c| c.divider_color_picked(color)));
    playlist.on_divider_hex_typed(|hex| with_controller(|c| c.divider_hex_typed(&hex)));
    playlist.on_divider_color_done(|| with_controller(|c| c.divider_color_done()));

    let reflow = ui.global::<ui::Reflow>();
    reflow.on_edited(|row, text| with_controller(|c| c.reflow_edited(row, &text)));
    reflow.on_focused(|row| with_controller(|c| c.reflow_focused(row)));
    reflow.on_typing(|row, on| with_controller(|c| c.reflow_typing(row, on)));
    reflow.on_insert_break(|row, at| with_controller(|c| c.reflow_break(row, at)));
    reflow.on_delete_break(|row| with_controller(|c| c.reflow_merge(row)));
}
