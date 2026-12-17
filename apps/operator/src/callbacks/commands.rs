//! Settings → Hotkeys: the commands' keys (ADR-0015).

use super::place;
use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let commands = ui.global::<ui::Commands>();
    commands.on_record(|row| with_controller(|c| c.commands_record(place(row))));
    commands.on_clear(|row| with_controller(|c| c.commands_clear(place(row))));
    commands.on_reset(|row| with_controller(|c| c.commands_reset(place(row))));
}
