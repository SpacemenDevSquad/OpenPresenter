//! What the output engine tells the operator.

use crate::displays::DisplayInfo;
use crate::props::PropShown;
use model::Presentation;
use serde::{Deserialize, Serialize};

/// Changes reported by the output engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// A presentation was loaded.
    PresentationChanged {
        /// Its name.
        name: String,
        /// The presentation.
        presentation: Presentation,
    },
    /// The live slide, clear or black changed.
    LiveChanged(LiveState),
    /// The props on screen changed (ADR-0014): every prop put on screen,
    /// and where it shows.
    PropsChanged {
        /// The props.
        props: Vec<PropShown>,
    },
    /// Displays were connected, disconnected or (un)assigned.
    DisplaysChanged {
        /// Every connected display, then assigned ones that aren't connected.
        displays: Vec<DisplayInfo>,
    },
    /// Where the live slide's video or sound is: sent when it starts,
    /// pauses or jumps, and a few times a second while it plays. `None`
    /// when the live slide has no video or sound, or more than one.
    PlaybackChanged(Option<Playback>),
}

/// Where the live slide's only video or sound is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Playback {
    /// Milliseconds from the beginning of its file.
    pub position_ms: u64,
    /// How long its file is, once known.
    pub duration_ms: Option<u64>,
    /// Paused, or ended without looping.
    pub paused: bool,
}

/// Everything the output engine knows, sent in [`ServerMessage::Welcome`](crate::ServerMessage::Welcome).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OutputState {
    /// Name of the loaded presentation (empty if none).
    pub name: String,
    /// The loaded presentation (empty if none).
    pub presentation: Presentation,
    /// What is live.
    pub live: LiveState,
    /// The displays.
    pub displays: Vec<DisplayInfo>,
    /// The props put on screen (ADR-0014).
    #[serde(default)]
    pub props: Vec<PropShown>,
    /// Where the live slide's only video or sound is, if it has one.
    #[serde(default)]
    pub playback: Option<Playback>,
}

/// What is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LiveState {
    /// The live slide (across all items), or `None` if none chosen yet.
    pub slide: Option<usize>,
    /// The slide text is hidden.
    pub clear: bool,
    /// Every output is black.
    pub black: bool,
}

impl LiveState {
    /// The slide the audience actually sees, if any.
    pub fn visible_slide(&self) -> Option<usize> {
        if self.clear || self.black {
            None
        } else {
            self.slide
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/events.rs"]
mod tests;
