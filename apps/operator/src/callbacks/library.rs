//! The library: the sidebar's Library tab, and Settings → Library.

use super::place;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let library = ui.global::<ui::Library>();
    library.on_toggle(|| with_controller(|c| c.toggle_library()));
    library.on_searched(|query| with_controller(|c| c.library_searched(&query)));
    library.on_filter_changed(|index| with_controller(|c| c.library_filter_changed(place(index))));
    library.on_add_deck(|id| with_controller(|c| c.add_library_deck(i64::from(id))));
    library.on_open_deck(|id| with_controller(|c| c.open_library_deck(i64::from(id))));
    library.on_new_deck(|| with_controller(|c| c.new_library_deck()));
    library.on_rename_deck(|id| with_controller(|c| c.rename_library_deck(i64::from(id))));
    library.on_duplicate_deck(|id| with_controller(|c| c.duplicate_library_deck(i64::from(id))));
    library.on_export_deck(|id| with_controller(|c| c.export_library_deck(i64::from(id))));
    library.on_change_category(|id| with_controller(|c| c.change_deck_category(i64::from(id))));
    library.on_delete_deck(|id| with_controller(|c| c.delete_library_deck(i64::from(id))));
    library.on_import_all(|| with_controller(|c| c.import_library()));
    library.on_export_all(|| with_controller(|c| c.export_library()));
    library.on_clear(|| with_controller(|c| c.clear_library()));
    library.on_choose_folder(|| with_controller(|c| c.choose_library_folder()));
    library.on_reset_folder(|| with_controller(|c| c.reset_library_folder()));
    ui.global::<ui::AddSong>()
        .on_paste(|| with_controller(|c| c.add_pasted_lyrics()));
    library.on_create_category(|name| with_controller(|c| c.create_category(&name)));
    library.on_rename_category(|id| with_controller(|c| c.rename_category(i64::from(id))));
    library.on_delete_category(|id| with_controller(|c| c.delete_category(i64::from(id))));
}
