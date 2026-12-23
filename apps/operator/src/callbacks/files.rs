//! The File menu.

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let files = ui.global::<ui::Files>();
    files.on_new(|| with_controller(|c| c.file_new()));
    files.on_open(|| with_controller(|c| c.file_open()));
    files.on_save(|| {
        with_controller(|c| {
            c.file_save();
        })
    });
    files.on_save_as(|| {
        with_controller(|c| {
            c.file_save_as();
        })
    });
    files.on_import_text(|| with_controller(|c| c.file_import_text()));
    files
        .on_import_propresenter_folder(|| with_controller(|c| c.file_import_propresenter_folder()));
    files.on_export_bundle(|| with_controller(|c| c.file_export_bundle()));
    files.on_import_bundle(|| with_controller(|c| c.file_import_bundle()));
    files.on_open_recent(|index| with_controller(|c| c.open_recent(index)));
    files.on_cancel_import(|| with_controller(|c| c.importing_cancel()));
    files.on_import_powerpoint(|| with_controller(|c| c.file_import_powerpoint()));
    files.on_import_bible_verses(|| with_controller(|c| c.open_verses_dialog()));
    files.on_import_propresenter_songs(|| with_controller(|c| c.file_import_propresenter_songs()));
    files.on_import_propresenter_playlist(|| {
        with_controller(|c| c.file_import_propresenter_playlist())
    });
    files.on_import_deck(|| with_controller(|c| c.file_import_deck()));
    files.on_import_macro(|| with_controller(|c| c.file_import_macro()));
}
