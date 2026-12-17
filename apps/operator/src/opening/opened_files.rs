//! Files opened from the system (ADR-0019): double-clicked or dropped on the
//! Dock icon (macOS, through `macos.rs`), handed over by a second copy of
//! OpenPresenter (`instance.rs`), or named when starting it. They wait here
//! until the controller exists, then open as if dropped on the window.

use std::path::PathBuf;
use std::sync::Mutex;

/// Files that arrived and haven't been handed to the controller yet.
static WAITING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Files to open, from any thread. With none, the window just comes to the
/// front (another copy was started).
pub fn arrived(paths: Vec<PathBuf>) {
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.extend(paths);
    }
    // Fails only once the window has closed; nothing to open then.
    let _ = slint::invoke_from_event_loop(deliver);
}

/// Hands the waiting files to the controller, if it exists yet; otherwise
/// they wait for the call after it is made.
pub fn deliver() {
    crate::controller::with_controller(|controller| {
        let paths = WAITING
            .lock()
            .map(|mut waiting| std::mem::take(&mut *waiting))
            .unwrap_or_default();
        controller.bring_to_front();
        if !paths.is_empty() {
            controller.open_files(paths);
        }
    });
}
