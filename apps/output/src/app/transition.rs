//! Fading from one image to the next.

use std::time::{Duration, Instant};

/// A running crossfade, shared by every output.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Transition {
    pub(crate) started: Instant,
    pub(crate) duration: Duration,
}

impl Transition {
    /// Progress from 0.0 (old image) to 1.0 (new image) of this fade if it
    /// lasts `duration`: the deck's [`Transition::duration`], or a
    /// screen's own fade time (ADR-0010), so a display with its own starts
    /// with the others and finishes at its own pace.
    pub(crate) fn amount_over(&self, now: Instant, duration: Duration) -> f32 {
        if duration.is_zero() {
            return 1.0;
        }
        (now.saturating_duration_since(self.started).as_secs_f32() / duration.as_secs_f32())
            .min(1.0)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/transition.rs"]
mod tests;
