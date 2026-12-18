//! The answers to every dialog, and the New Label pop-out.

use super::place;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    ui.global::<ui::CategoryDialog>()
        .on_answer(|ok| with_controller(|c| c.category_dialog_answer(ok)));

    let theme_dialog = ui.global::<ui::ThemeDialog>();
    theme_dialog.on_answer(|ok| with_controller(|c| c.theme_dialog_answer(ok)));
    theme_dialog
        .on_choice_changed(|choice| with_controller(|c| c.theme_choice_changed(place(choice))));

    ui.global::<ui::ConflictDialog>()
        .on_answer(|choice| with_controller(|c| c.conflict_answer(choice)));

    ui.global::<ui::ConfirmDialog>()
        .on_answer(|confirmed| with_controller(|c| c.confirm_answer(confirmed)));

    ui.global::<ui::NameDialog>()
        .on_answer(|ok| with_controller(|c| c.name_dialog_answer(ok)));

    ui.global::<ui::ProgressDialog>()
        .on_stopped(|| with_controller(|c| c.stop_library_work()));

    ui.global::<ui::RestoreDialog>()
        .on_answer(|choice| with_controller(|c| c.restore_answer(choice)));

    let media_dialog = ui.global::<ui::MediaDialog>();
    media_dialog.on_chosen(|index| with_controller(|c| c.stored_media_chosen(place(index))));
    media_dialog.on_searched(|text| with_controller(|c| c.stored_media_searched(&text)));
    media_dialog.on_import(|| with_controller(|c| c.stored_media_import()));
    media_dialog.on_cancel(|| with_controller(|c| c.close_media_dialog()));

    let labels = ui.global::<ui::SlideLabels>();
    labels.on_color_picked(|color| with_controller(|c| c.new_label_color_picked(color)));
    labels.on_hex_typed(|hex| with_controller(|c| c.new_label_hex_typed(&hex)));
    labels.on_add(|| with_controller(|c| c.add_new_label()));

    ui.global::<ui::UpdateDialog>()
        .on_answer(|answer| with_controller(|c| c.update_dialog_answer(answer)));
}
