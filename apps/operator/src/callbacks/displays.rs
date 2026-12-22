//! Settings → Displays, and its dialogs.

use crate::controller::output::display_edit::SplitChange;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let displays = ui.global::<ui::Displays>();
    displays.on_highlight(|label| with_controller(|c| c.highlight_display(&label)));
    displays.on_add(|label| with_controller(|c| c.add_display(&label)));
    displays.on_remove(|label| with_controller(|c| c.remove_display(&label)));
    displays.on_open_edit(|label| with_controller(|c| c.open_display_edit(&label)));
    displays.on_select_output(|index, range, toggle| {
        with_controller(|c| c.select_edit_output(index.max(0) as usize, range, toggle));
    });
    displays.on_output_toggled(|| with_controller(|c| c.edit_output_toggled()));
    let split = |change| move || with_controller(|c| c.change_edit_split(change));
    displays.on_split_horizontally(split(SplitChange::AddColumn));
    displays.on_split_vertically(split(SplitChange::AddRow));
    displays.on_remove_column(split(SplitChange::RemoveColumn));
    displays.on_remove_row(split(SplitChange::RemoveRow));
    displays.on_save_edit(|| with_controller(|c| c.save_display_edit()));
    displays.on_keep_trial(|| with_controller(|c| c.keep_trial_display()));
    displays.on_revert_trial(|| with_controller(|c| c.revert_trial_display()));
    displays.on_settings_shown(|| with_controller(|c| c.displays_settings_shown()));
}
