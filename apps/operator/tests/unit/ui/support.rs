//! Opening the window for a test, and clicking in it.

use crate::ui::AppWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Window};
use std::time::Duration;

/// The window in this size, not shown yet.
pub(super) fn window(width: f32, height: f32) -> AppWindow {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().expect("the UI loads");
    ui.window().set_size(LogicalSize::new(width, height));
    ui
}

/// Time goes by.
pub(super) fn wait(milliseconds: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(milliseconds));
}

/// A click, with this many milliseconds after each step of it.
pub(super) fn click_at(window: &Window, position: LogicalPosition, pause: u64) {
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        window.dispatch_event(event);
        wait(pause);
    }
}

/// Clicks the one button with this name.
pub(super) fn click_named(ui: &AppWindow, name: &str) {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    let found: Vec<_> = ElementHandle::find_by_accessible_label(ui, name)
        .filter(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .collect();
    let [control] = found.as_slice() else {
        panic!("{} buttons are called {name}", found.len());
    };
    let (corner, size) = (control.absolute_position(), control.size());
    let position = LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    click_at(ui.window(), position, 10);
}
