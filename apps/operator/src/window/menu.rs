//! The Window menu: its commands, and making it the system's own Window
//! menu on macOS (ADR-0015).

use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

/// The Window menu: 0 minimize, 1 zoom (maximize or restore), 2 full
/// screen on or off.
pub(crate) fn window_command(ui: &AppWindow, command: i32) {
    let window = ui.window();
    match command {
        0 => window.set_minimized(true),
        1 => window.set_maximized(!window.is_maximized()),
        2 => {
            let full_screen = !window.is_fullscreen();
            window.set_fullscreen(full_screen);
            // macOS tells once it has entered: until then the window's
            // buttons are still in the top bar.
            if !(full_screen && cfg!(target_os = "macos")) {
                ui.global::<ui::AppActions>()
                    .set_window_full_screen(full_screen);
            }
            // The item's title changed, so Slint may have rebuilt the menu.
            #[cfg(target_os = "macos")]
            register_window_menu_soon(0);
        }
        _ => {}
    }
}

/// Registers the Window menu with macOS once Slint has built the menu bar,
/// trying a few times while the window opens.
#[cfg(target_os = "macos")]
pub(crate) fn register_window_menu_soon(attempt: u32) {
    const ATTEMPTS: u32 = 10;
    slint::Timer::single_shot(std::time::Duration::from_millis(100), move || {
        if !super::macos::register_window_menu() && attempt + 1 < ATTEMPTS {
            register_window_menu_soon(attempt + 1);
        }
    });
}
