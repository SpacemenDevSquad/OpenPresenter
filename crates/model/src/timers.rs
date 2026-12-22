//! Timers in the Show tab's quick menu, kept in the library.

use serde::{Deserialize, Serialize};

/// A timer: what it is called and what it counts down. Started, stopped
/// and reset from the quick menu; it always starts reset when
/// OpenPresenter opens, so only these choices are kept.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Timer {
    /// Its name in the list.
    pub name: String,
    /// What it counts down.
    pub counts: TimerCount,
    /// At zero it counts on as overtime ("-0:12") instead of stopping.
    pub keep_counting: bool,
}

/// What a timer counts down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerCount {
    /// A length of time, such as 5 minutes.
    Length {
        /// How long, in seconds.
        seconds: u32,
    },
    /// The time left until a time of day, such as 10:30 AM.
    UntilTime {
        /// The hour, 0 to 23.
        hour: u8,
        /// The minute, 0 to 59.
        minute: u8,
    },
}

impl Default for TimerCount {
    /// Five minutes.
    fn default() -> Self {
        Self::Length { seconds: 5 * 60 }
    }
}
