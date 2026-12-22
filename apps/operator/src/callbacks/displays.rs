//! Settings → Displays, and its dialogs.

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let displays = ui.global::<ui::Displays>();
    displays.on_highlight(|label| with_controller(|c| c.highlight_display(&label)));
    displays.on_add(|label| with_controller(|c| c.add_display(&label)));
    displays.on_remove(|label| with_controller(|c| c.remove_display(&label)));
    displays.on_save_edit(|| with_controller(|c| c.save_display_edit()));
    displays.on_keep_trial(|| with_controller(|c| c.keep_trial_display()));
    displays.on_revert_trial(|| with_controller(|c| c.revert_trial_display()));
    displays.on_settings_shown(|| with_controller(|c| c.displays_settings_shown()));
}
