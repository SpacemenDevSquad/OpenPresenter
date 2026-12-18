//! Jumps made with Show's bar, one at a time: dragging asks for many, and
//! each must finish (its picture decoded) before the next starts, or none
//! would ever show. Only the newest waiting one is kept.

use std::time::{Duration, Instant};

/// A jump that hasn't finished by now is given up on, so a lost message
/// can't stop the bar for good.
const STUCK_AFTER: Duration = Duration::from_secs(1);

/// The jump under way, and the one waiting for it.
#[derive(Debug, Default)]
pub(crate) struct Seeking {
    /// Where it is jumping to, in milliseconds, and since when.
    under_way: Option<(u64, Instant)>,
    /// The newest jump asked for meanwhile.
    waiting: Option<u64>,
}

impl Seeking {
    /// A jump to `position_ms` was asked for: `Some` if it should start
    /// now, otherwise it waits for the one under way.
    pub(crate) fn request(&mut self, position_ms: u64, now: Instant) -> Option<u64> {
        if let Some((_, since)) = self.under_way
            && now.duration_since(since) < STUCK_AFTER
        {
            self.waiting = Some(position_ms);
            return None;
        }
        self.under_way = Some((position_ms, now));
        self.waiting = None;
        Some(position_ms)
    }

    /// The jump under way finished: the waiting one, if any, starts now.
    pub(crate) fn finished(&mut self, now: Instant) -> Option<u64> {
        self.under_way = None;
        let next = self.waiting.take()?;
        self.under_way = Some((next, now));
        Some(next)
    }

    /// The jump couldn't start.
    pub(crate) fn failed(&mut self) {
        self.under_way = None;
    }

    /// Where it is going, while jumping (the player can't say where it is
    /// then, and would report 0).
    pub(crate) fn target(&self) -> Option<u64> {
        self.waiting
            .or_else(|| self.under_way.map(|(position_ms, _)| position_ms))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/video/player/seeking.rs"]
mod tests;
