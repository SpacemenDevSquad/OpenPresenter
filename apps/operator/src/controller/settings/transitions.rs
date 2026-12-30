//! Choosing a deck's transition (ADR-0005): its kind, time and direction,
//! the same way on the Edit view's Slides tab and Settings → Deck.

use crate::controller::settings::deck_defaults::{format_seconds, parse_seconds};
use model::{Direction, MAX_FADE_MS, Transition, TransitionKind};

/// A change to a transition, from the Edit view's Slides tab or Settings →
/// Deck (ADR-0005).
#[derive(Debug, Clone, PartialEq)]
pub enum TransitionChange {
    /// A kind chosen from the menu ([`TransitionKind::ALL`] index).
    Kind(i32),
    /// Seconds typed into the time.
    Time(String),
    /// The time's arrows: a tenth of a second down (-1) or up (1).
    Step(i32),
    /// A direction chosen from the menu ([`Direction::ALL`] index).
    Direction(i32),
}

impl TransitionChange {
    /// Changes `transition`. Returns whether it changed (text that isn't
    /// a number doesn't).
    pub(crate) fn apply(&self, transition: &mut Transition) -> bool {
        let before = *transition;
        match self {
            Self::Kind(index) => {
                if let Some(kind) = usize::try_from(*index)
                    .ok()
                    .and_then(|index| TransitionKind::ALL.get(index))
                {
                    transition.kind = *kind;
                }
            }
            Self::Time(text) => {
                if let Some(milliseconds) = parse_seconds(text) {
                    transition.duration_ms = milliseconds;
                }
            }
            Self::Step(step) => {
                transition.duration_ms = crate::controller::editor::deck_settings::stepped_fade(
                    transition.duration_ms,
                    *step,
                );
            }
            Self::Direction(index) => {
                if let Some(direction) = usize::try_from(*index)
                    .ok()
                    .and_then(|index| Direction::ALL.get(index))
                {
                    transition.direction = *direction;
                }
            }
        }
        *transition != before
    }
}

impl TransitionChange {
    /// The same change made in a prop's menu (ADR-0014), whose kinds are
    /// [`TransitionKind::FOR_PROPS`]: its kind index turned into one of
    /// [`TransitionKind::ALL`].
    pub(crate) fn made_in_prop_menu(self) -> Self {
        match self {
            Self::Kind(index) => Self::Kind(
                usize::try_from(index)
                    .ok()
                    .and_then(|index| TransitionKind::FOR_PROPS.get(index))
                    .and_then(|kind| TransitionKind::ALL.iter().position(|all| all == kind))
                    .map_or(-1, |index| index as i32),
            ),
            other => other,
        }
    }
}

/// A transition as the menus and the time field show it.
pub(crate) struct ShownTransition {
    /// Its kind's place in [`TransitionKind::ALL`].
    pub kind: i32,
    /// Its time, in seconds.
    pub time: String,
    /// Its direction's place in [`Direction::ALL`].
    pub direction: i32,
}

impl ShownTransition {
    pub(crate) fn of(transition: &Transition) -> Self {
        let place = |found: Option<usize>| found.map_or(0, |index| index as i32);
        Self {
            kind: place(
                TransitionKind::ALL
                    .iter()
                    .position(|kind| *kind == transition.kind),
            ),
            time: format_seconds(transition.duration_ms.min(MAX_FADE_MS)),
            direction: place(
                Direction::ALL
                    .iter()
                    .position(|direction| *direction == transition.direction),
            ),
        }
    }
}

impl ShownTransition {
    /// A prop's transition as its menus show it (ADR-0014): the kind's
    /// place in [`TransitionKind::FOR_PROPS`].
    pub(crate) fn of_prop(transition: &Transition) -> Self {
        let mut shown = Self::of(transition);
        shown.kind = TransitionKind::FOR_PROPS
            .iter()
            .position(|kind| *kind == transition.kind)
            .map_or(0, |index| index as i32);
        shown
    }
}

/// A slide's own transition after its override box is ticked (`on`) or
/// cleared: ticking starts from the deck's `deck_transition`, so nothing
/// changes until a setting does; clearing goes back to the deck's.
pub(crate) fn overridden(
    own: Option<Transition>,
    on: bool,
    deck_transition: Transition,
) -> Option<Transition> {
    match (on, own) {
        (false, _) => None,
        (true, Some(own)) => Some(own),
        (true, None) => Some(deck_transition),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/settings/transitions.rs"]
mod tests;
