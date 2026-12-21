//! The Show tab's Timers, and the window that makes or changes one.

use super::place;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let timers = ui.global::<ui::QuickTimers>();
    timers.on_opened(|| with_controller(|c| c.timers_opened()));
    timers.on_start_stop(|row| with_controller(|c| c.timers_start_stop(place(row))));
    timers.on_reset(|row| with_controller(|c| c.timers_reset(place(row))));
    timers.on_add(|| with_controller(|c| c.timers_add()));
    timers.on_edit(|row| with_controller(|c| c.timers_edit(place(row))));
    timers.on_delete(|row| with_controller(|c| c.timers_delete(place(row))));
    timers.on_dialog_done(|| with_controller(|c| c.timers_dialog_done()));
    timers.on_dialog_cancel(|| with_controller(|c| c.timers_dialog_cancel()));
}
