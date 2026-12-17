//! Commands that act on the whole app: undo, the Edit and Window menus,
//! links and quitting.

use crate::controller::with_controller;
use crate::ui::{self, AppWindow};
use crate::window::menu::window_command;
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    let app_actions = ui.global::<ui::AppActions>();
    app_actions.on_open_link(|url| with_controller(|c| c.open_web_link(&url)));
    app_actions.on_undo(|| with_controller(|c| c.undo()));
    let ui_handle = ui.as_weak();
    app_actions.on_edit_command(move |command| {
        let tab = ui_handle
            .upgrade()
            .map_or(-1, |ui| ui.global::<ui::Navigation>().get_current_tab());
        with_controller(|c| c.edit_command(tab, command));
    });
    let ui_handle = ui.as_weak();
    app_actions.on_window_command(move |command| {
        if let Some(ui) = ui_handle.upgrade() {
            window_command(&ui, command);
        }
    });
    app_actions.on_redo(|| with_controller(|c| c.redo()));
    app_actions.on_quit_requested(|| {
        let mut quit = false;
        with_controller(|c| quit = c.quit());
        if quit {
            let _ = slint::quit_event_loop();
        }
    });
}
