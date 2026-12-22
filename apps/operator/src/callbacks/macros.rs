//! The Macros tab's canvas and list, and macro hotkeys (ADR-0014).

use super::place;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let macros = ui.global::<ui::Macros>();
    macros.on_start_new(|kind, x, y| with_controller(|c| c.macros_start_new(kind, x, y)));
    macros.on_drag_start(|id| with_controller(|c| c.macros_drag_start(place(id))));
    macros.on_drag_to(|x, y| with_controller(|c| c.macros_drag_to(x, y)));
    macros.on_drop(|delete| with_controller(|c| c.macros_drop(delete)));
    macros.on_shown(|| with_controller(|c| c.macros_shown()));
    macros.on_undo(|| with_controller(|c| c.macros_undo()));
    macros.on_redo(|| with_controller(|c| c.macros_redo()));
    macros.on_hover(|id, slot, over| {
        with_controller(|c| c.macros_hover(place(id), place(slot), over))
    });
    macros.on_detach(|id, slot, x, y| {
        with_controller(|c| c.macros_detach(place(id), place(slot), x, y))
    });
    macros.on_set_value(|id, slot, text| {
        with_controller(|c| c.macros_set_value(place(id), place(slot), &text))
    });
    macros.on_choose(|id, slot, row| {
        with_controller(|c| c.macros_choose(place(id), place(slot), place(row)))
    });
    macros.on_choose_in_palette(|kind, slot, row| {
        with_controller(|c| c.macros_choose_in_palette(kind, place(slot), place(row)))
    });
    macros.on_run_pinned(|row| with_controller(|c| c.macros_run_pinned(place(row))));
    macros.on_run_selected(|| with_controller(|c| c.macros_run_selected()));
    macros.on_change_symbol(|row| with_controller(|c| c.macros_change_symbol(place(row))));
    macros.on_toggle_pin(|row| with_controller(|c| c.macros_toggle_pin(place(row))));
    macros.on_dialog_done(|name, symbol| with_controller(|c| c.macros_dialog_done(&name, symbol)));
    macros.on_dialog_cancel(|| with_controller(|c| c.macros_dialog_cancel()));
    macros.on_record_hotkey(|row| with_controller(|c| c.macros_record_hotkey(place(row))));
    macros.on_clear_hotkey(|row| with_controller(|c| c.macros_clear_hotkey(place(row))));
    macros.on_stop_recording(|| with_controller(|c| c.macros_stop_recording()));
    macros.on_press(|id, add| with_controller(|c| c.macros_press(place(id), add)));
    macros.on_select_in(|x1, y1, x2, y2, add| {
        with_controller(|c| c.macros_select_in(x1, y1, x2, y2, add))
    });
    macros.on_delete_blocks(|| with_controller(|c| c.macros_delete_blocks()));
    macros.on_copy_blocks(|| with_controller(|c| c.macros_copy_blocks()));
    macros.on_cut_blocks(|| with_controller(|c| c.macros_cut_blocks()));
    macros.on_paste_blocks(|| with_controller(|c| c.macros_paste_blocks()));
    macros.on_duplicate_blocks(|| with_controller(|c| c.macros_duplicate_blocks()));
    macros.on_block_width(|kind, width| with_controller(|c| c.macros_block_width(kind, width)));
    macros.on_add(|| with_controller(|c| c.macros_add()));
    macros.on_select(|row| with_controller(|c| c.macros_select(place(row))));
    macros.on_rename(|row, name| with_controller(|c| c.macros_rename(place(row), &name)));
    macros.on_duplicate(|row| with_controller(|c| c.macros_duplicate(place(row))));
    macros.on_export(|row| with_controller(|c| c.macros_export(place(row))));
    macros.on_delete(|row| with_controller(|c| c.macros_delete(place(row))));
}
