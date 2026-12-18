//! Keeping a client that keeps reconnecting from filling the log: an old
//! operator that can't read our answers retries without end.

use std::time::{Duration, Instant};

/// Allows one log line per interval, counting the ones it held back.
#[derive(Debug)]
pub(crate) struct LogThrottle {
    interval: Duration,
    last: Option<Instant>,
    skipped: u64,
}

impl LogThrottle {
    /// A throttle allowing one line per `interval`.
    pub(crate) const fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
            skipped: 0,
        }
    }

    /// `Some(lines held back since the last one)` if a line may be written
    /// at `now`, otherwise `None` (and it is counted).
    pub(crate) fn allow(&mut self, now: Instant) -> Option<u64> {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) < self.interval)
        {
            self.skipped += 1;
            return None;
        }
        self.last = Some(now);
        Some(std::mem::take(&mut self.skipped))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/server/log_throttle.rs"]
mod tests;
