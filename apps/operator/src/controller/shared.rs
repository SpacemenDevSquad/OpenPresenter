//! The app's one controller, and how callbacks and other threads reach it.

use super::Controller;
use std::cell::RefCell;

thread_local! {
    /// The controller lives on the UI thread. Messages from other threads
    /// reach it through `slint::invoke_from_event_loop`, which runs code on
    /// this thread, where it is found here.
    static CONTROLLER: RefCell<Option<Controller>> = const { RefCell::new(None) };
}

/// Runs `action` with the controller, if it exists.
pub(crate) fn with_controller(action: impl FnOnce(&mut Controller)) {
    CONTROLLER.with(|cell| {
        if let Some(controller) = cell.borrow_mut().as_mut() {
            action(controller);
        }
    });
}

/// Runs `action` with the controller on the window thread, from any thread,
/// once the window gets to it. Dropped if the window has closed.
pub(crate) fn with_controller_later(action: impl FnOnce(&mut Controller) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with_controller(action));
}

/// Runs `action` with the controller unless it is already in use (for
/// example while it shows a dialog). Returns false if it was in use.
pub(crate) fn try_with_controller(action: impl FnOnce(&mut Controller)) -> bool {
    CONTROLLER.with(|cell| match cell.try_borrow_mut() {
        Ok(mut controller) => {
            if let Some(controller) = controller.as_mut() {
                action(controller);
            }
            true
        }
        Err(_) => false,
    })
}

/// From now on this controller answers.
pub(crate) fn start(controller: Controller) {
    CONTROLLER.with(|cell| *cell.borrow_mut() = Some(controller));
}

/// The window has closed: nothing more to answer.
pub(crate) fn stop() {
    CONTROLLER.with(|cell| *cell.borrow_mut() = None);
}
