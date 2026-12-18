//! What a failed handshake with the output engine means (ADR-0001).
//!
//! Both programs come from one install, so an engine of another version is
//! one left running from before (after a crash, or an update). It answers
//! `Rejected` and quits; the operator then starts its own. An engine from
//! before the version check (v0.14 and earlier) can't read our hello and
//! just hangs up, and can't be told to quit, so the user has to.

use std::time::{Duration, Instant};

/// How long an engine of another version gets to quit after rejecting us.
const REPLACE_TIMEOUT: Duration = Duration::from_secs(10);

/// Hang-ups in a row, before any answer, that mean an engine too old to
/// read our hello.
const OLD_ENGINE_HANG_UPS: u32 = 3;

/// What to do after a handshake that didn't end in `Welcome`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Wait a moment and connect again.
    Retry,
    /// The engine we started ourselves is another version (this one): the
    /// install is broken.
    WrongVersion(String),
    /// An engine too old to answer is running, and the user must quit it.
    OldEngine,
}

/// Remembers failed handshakes until one succeeds.
#[derive(Debug, Default)]
pub(crate) struct VersionCheck {
    /// The version of the engine that rejected us and is quitting, and
    /// since when.
    replacing: Option<(String, Instant)>,
    hang_ups: u32,
}

impl VersionCheck {
    /// The engine welcomed us: forget the failures.
    pub(crate) fn welcomed(&mut self) {
        *self = Self::default();
    }

    /// An engine of `their_version` rejected us. The first time, it is an
    /// old engine making way; the same one again, it's still quitting.
    /// Anything else is an engine we started, so the install is broken.
    pub(crate) fn rejected(&mut self, their_version: String, now: Instant) -> Verdict {
        self.hang_ups = 0;
        match &self.replacing {
            None => {
                self.replacing = Some((their_version, now));
                Verdict::Retry
            }
            Some((old_version, since))
                if *old_version == their_version
                    && now.duration_since(*since) < REPLACE_TIMEOUT =>
            {
                Verdict::Retry
            }
            Some(_) => Verdict::WrongVersion(their_version),
        }
    }

    /// The engine hung up before answering. While an old engine is
    /// quitting that's expected; otherwise a few in a row mean an engine
    /// that can't read our hello.
    pub(crate) fn hung_up(&mut self, now: Instant) -> Verdict {
        if let Some((_, since)) = &self.replacing
            && now.duration_since(*since) < REPLACE_TIMEOUT
        {
            return Verdict::Retry;
        }
        self.hang_ups += 1;
        if self.hang_ups >= OLD_ENGINE_HANG_UPS {
            Verdict::OldEngine
        } else {
            Verdict::Retry
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/connection/version_check.rs"]
mod tests;
