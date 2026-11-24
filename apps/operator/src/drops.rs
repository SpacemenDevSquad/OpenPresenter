//! Files dragged onto the window from Finder, Explorer or a file manager
//! (ADR-0016).
//!
//! Slint has no event for files dropped from outside the app, so this reads
//! winit's `DroppedFile` through Slint's winit hook (its `unstable-winit-030`
//! feature; the operator doesn't depend on winit itself). Where the window
//! isn't a winit window, or winit doesn't report drops (Wayland), nothing
//! happens and the File menu still imports.
//!
//! winit reports each file of a drop separately, so they are collected for
//! a moment and handled together: dropping twenty songs asks for a category
//! once. A drop that arrives while a dialog is open waits until it closes.

use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;

/// How long to wait for more files of the same drop.
const COLLECT_FOR: Duration = Duration::from_millis(150);

thread_local! {
    static DROPPED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    static TIMER: slint::Timer = slint::Timer::default();
}

/// Starts watching `window` for dropped files.
pub fn watch(window: &slint::Window) {
    window.on_winit_window_event(|_, event| {
        if let WindowEvent::DroppedFile(path) = event {
            tracing::debug!(file = %path.display(), "file dropped on the window");
            DROPPED.with(|dropped| dropped.borrow_mut().push(path.clone()));
            deliver_soon();
        }
        EventResult::Propagate
    });
}

fn deliver_soon() {
    TIMER.with(|timer| timer.start(slint::TimerMode::SingleShot, COLLECT_FOR, deliver));
}

fn deliver() {
    let paths = DROPPED.with(|dropped| std::mem::take(&mut *dropped.borrow_mut()));
    if paths.is_empty() {
        return;
    }
    let delivered =
        crate::try_with_controller(|controller| controller.files_dropped(paths.clone()));
    if !delivered {
        // The controller is busy (a dialog is open): try again later,
        // keeping the order the files arrived in.
        DROPPED.with(|dropped| {
            let mut dropped = dropped.borrow_mut();
            let newer = std::mem::replace(&mut *dropped, paths);
            dropped.extend(newer);
        });
        deliver_soon();
    }
}
