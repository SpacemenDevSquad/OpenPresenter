//! The answers to every dialog.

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

    let label_dialog = ui.global::<ui::LabelDialog>();
    label_dialog.on_color_picked(|color| with_controller(|c| c.label_dialog_color_picked(color)));
    label_dialog.on_hex_typed(|hex| with_controller(|c| c.label_dialog_hex_typed(&hex)));
    label_dialog.on_answer(|ok| with_controller(|c| c.label_dialog_answer(ok)));

    ui.global::<ui::UpdateDialog>()
        .on_answer(|answer| with_controller(|c| c.update_dialog_answer(answer)));
}
