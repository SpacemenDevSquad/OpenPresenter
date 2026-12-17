//! What a press on an empty part of the top bar does: moving the mouse
//! moves the window, and a second press soon after is a double-click.

use std::time::{Duration, Instant};

/// Two presses this close together are a double-click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// How far the mouse moves, in points, before the window follows. macOS
/// complains about a move that ends without having begun, so a plain click
/// must not start one.
const DRAG_DISTANCE: f64 = 4.0;

/// The mouse button over the empty parts of the bar.
#[derive(Debug, Default)]
pub(super) struct BarPress {
    /// Where the pointer is, in points.
    pointer: (f64, f64),
    /// Where the press that may still move the window was.
    start: Option<(f64, f64)>,
    /// The bar took the press, so it takes the release too.
    held: bool,
    /// When the bar was last pressed, if a double-click can follow.
    last: Option<Instant>,
}

impl BarPress {
    /// The pointer moved. True if the window should start moving now.
    pub(super) fn pointer_moved(&mut self, x: f64, y: f64) -> bool {
        self.pointer = (x, y);
        let Some(start) = self.start else {
            return false;
        };
        if (x - start.0).hypot(y - start.1) < DRAG_DISTANCE {
            return false;
        }
        // The system moves the window from here on, and keeps the release
        // to itself.
        self.start = None;
        self.held = false;
        self.last = None;
        true
    }

    /// An empty part was pressed. True for a double-click.
    pub(super) fn pressed(&mut self, now: Instant) -> bool {
        self.held = true;
        let double = self
            .last
            .is_some_and(|last| now.duration_since(last) < DOUBLE_CLICK);
        self.start = (!double).then_some(self.pointer);
        self.last = (!double).then_some(now);
        double
    }

    /// The button was let go. True if the press was the bar's.
    pub(super) fn released(&mut self) -> bool {
        self.start = None;
        std::mem::take(&mut self.held)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/window/bar_press.rs"]
mod tests;
