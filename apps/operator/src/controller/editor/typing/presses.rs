//! Telling clicks, double-clicks and drags apart.

use std::ops::Range;
use std::time::{Duration, Instant};

/// Presses closer together than this, in time and in points on screen (as
/// the mouse moves, not the pixels of a Retina screen), count as a double
/// or triple click. The same as Slint's own, which decides the double-click
/// that starts typing.
const MULTI_CLICK_TIME: Duration = Duration::from_millis(500);

pub(crate) const MULTI_CLICK_POINTS: f32 = 10.0;

/// The last press on the text being typed.
#[derive(Debug, Clone)]
pub(crate) struct Press {
    pub(crate) at: Instant,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// 1, 2 or 3: a click, double-click or triple-click.
    pub(crate) clicks: u8,
    /// Shift was held: selects from where the caret was.
    pub(crate) extend: bool,
    /// What the press selected (the caret, a word or a line); a drag keeps
    /// it selected. `None` until the text has been drawn: typing has only
    /// just started, and where the letters are isn't known yet.
    pub(crate) origin: Option<Range<usize>>,
    /// The mouse left the press's spot, so it was a drag, not a click.
    pub(crate) dragged: bool,
    /// Where a drag got to while `origin` wasn't known yet.
    pub(crate) drag_to: Option<(f32, f32)>,
}

impl Press {
    pub(crate) fn new(at: Instant, x: f32, y: f32, clicks: u8, extend: bool) -> Self {
        Self {
            at,
            x,
            y,
            clicks,
            extend,
            origin: None,
            dragged: false,
            drag_to: None,
        }
    }

    /// Which click a new press at (`x`, `y`) is: 2 or 3 if it follows this
    /// one closely in time and place (`near`, in slide pixels), otherwise
    /// the first. A fourth quick click starts over.
    pub(crate) fn next_click(&self, at: Instant, x: f32, y: f32, near: f32) -> u8 {
        if !self.dragged
            && !self.extend
            && at.duration_since(self.at) <= MULTI_CLICK_TIME
            && self.is_near(x, y, near)
        {
            self.clicks % 3 + 1
        } else {
            1
        }
    }

    pub(crate) fn is_near(&self, x: f32, y: f32, near: f32) -> bool {
        (x - self.x).abs() <= near && (y - self.y).abs() <= near
    }
}

/// `points` on screen as pixels of a slide `slide_width` wide, drawn on a
/// canvas of `canvas_width` **physical** pixels (`scale` to a point).
pub(crate) fn slide_distance(points: f32, slide_width: u32, canvas_width: u32, scale: f32) -> f32 {
    points * scale * slide_width.max(1) as f32 / canvas_width.max(1) as f32
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/editor/typing/presses.rs"]
mod tests;
