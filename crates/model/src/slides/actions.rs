//! What a slide does when it goes live (ADR-0005): runs macros, shows or
//! hides props, and starts, stops or resets timers.

use serde::{Deserialize, Serialize};

/// One thing a slide does when it goes live. It finds its macro, prop or
/// timer by the random key the library gave it, never by name or place,
/// so in another library it does nothing. The name is kept only to show
/// which one it was when it can't be found.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SlideAction {
    /// Runs a macro.
    Macro {
        /// The macro's key.
        key: i64,
        /// Its name when it was chosen.
        name: String,
    },
    /// Shows a prop or hides it.
    Prop {
        /// The prop's key.
        key: i64,
        /// Its name when it was chosen.
        name: String,
        /// Shows it, or hides it.
        show: bool,
    },
    /// Starts, stops or resets a timer.
    Timer {
        /// The timer's key.
        key: i64,
        /// Its name when it was chosen.
        name: String,
        /// What happens to it.
        does: TimerAction,
    },
}

impl SlideAction {
    /// The key of its macro, prop or timer.
    pub fn key(&self) -> i64 {
        match self {
            Self::Macro { key, .. } | Self::Prop { key, .. } | Self::Timer { key, .. } => *key,
        }
    }

    /// The name its macro, prop or timer had when it was chosen.
    pub fn name(&self) -> &str {
        match self {
            Self::Macro { name, .. } | Self::Prop { name, .. } | Self::Timer { name, .. } => name,
        }
    }
}

/// What a slide does to a timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimerAction {
    /// Counts down, from where it stopped.
    Start,
    /// Holds it where it is.
    Stop,
    /// Back to its full time, not counting.
    Reset,
}

impl TimerAction {
    /// Every one, in the order menus list them.
    pub const ALL: [TimerAction; 3] = [TimerAction::Start, TimerAction::Stop, TimerAction::Reset];
}
