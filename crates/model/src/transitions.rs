//! How a deck's slides give way to one another (ADR-0005).

use crate::defaults::{DEFAULT_FADE_MS, MAX_FADE_MS};
use serde::{Deserialize, Serialize};

/// The transition into each of a deck's slides: what it does, how long it
/// takes and which way it moves. Each deck has its own; new decks start
/// with Settings → Deck's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Transition {
    /// What it does.
    pub kind: TransitionKind,
    /// How long it takes, in milliseconds (unused by
    /// [`TransitionKind::None`]).
    pub duration_ms: u32,
    /// Which way it moves (used by Card, Wipe, Block and Push).
    pub direction: Direction,
}

impl Default for Transition {
    /// None: the next slide shows at once.
    fn default() -> Self {
        Self {
            kind: TransitionKind::None,
            duration_ms: DEFAULT_FADE_MS,
            direction: Direction::Left,
        }
    }
}

impl Transition {
    /// How long it takes, in milliseconds: 0 for None, at most
    /// [`MAX_FADE_MS`].
    pub fn duration(&self) -> u32 {
        match self.kind {
            TransitionKind::None => 0,
            _ => self.duration_ms.min(MAX_FADE_MS),
        }
    }
}

/// What a transition does, as PowerPoint's (and, for Confetti, Keynote's)
/// of the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TransitionKind {
    /// The next slide shows at once.
    #[default]
    None,
    /// The old slide fades into the next.
    Fade,
    /// The next slide slides in over the old one, which stays still
    /// (PowerPoint's Cover).
    Card,
    /// A soft edge sweeps across, showing the next slide behind it.
    Wipe,
    /// Both slides are faces of a block that turns a quarter turn
    /// (PowerPoint's Box, or Rotate).
    Block,
    /// The next slide pushes the old one off.
    Push,
    /// The old slide breaks into small pieces that tumble and fall away,
    /// showing the next one behind it.
    Confetti,
}

impl TransitionKind {
    /// Every kind, in the order the menus list them.
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Fade,
        Self::Card,
        Self::Wipe,
        Self::Block,
        Self::Push,
        Self::Confetti,
    ];

    /// The kinds a prop can come on with (ADR-0014), in the order its menu
    /// lists them: all but [`Block`](Self::Block), which turns one slide
    /// into another and has nothing to turn a prop from.
    pub const FOR_PROPS: [Self; 6] = [
        Self::None,
        Self::Fade,
        Self::Card,
        Self::Wipe,
        Self::Push,
        Self::Confetti,
    ];

    /// Whether it moves one way ([`Transition::direction`] is used).
    pub fn has_direction(self) -> bool {
        !matches!(self, Self::None | Self::Fade | Self::Confetti)
    }
}

/// Which way a transition moves: the way the next slide travels as it
/// comes in ("Left" comes in from the right).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Direction {
    /// Toward the left.
    #[default]
    Left,
    /// Toward the right.
    Right,
    /// Upward.
    Up,
    /// Downward.
    Down,
}

impl Direction {
    /// Every direction, in the order the menus list them.
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];
}

#[cfg(test)]
#[path = "../tests/unit/transitions.rs"]
mod tests;
