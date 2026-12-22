//! Going from one image to the next: a fade, or a deck's transition
//! (ADR-0005).

use crate::app::content::image::Content;
use std::time::{Duration, Instant};

/// A running transition on one output.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Transition {
    pub(crate) started: Instant,
    pub(crate) duration: Duration,
}

impl Transition {
    /// Progress from 0.0 (old image) to 1.0 (new image) of this transition.
    pub(crate) fn amount(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        (now.saturating_duration_since(self.started).as_secs_f32() / self.duration.as_secs_f32())
            .min(1.0)
    }
}

/// The shader's numbers for `transition` (see `OutputSurface::set_style`):
/// its kind and direction. `None` for no transition (a cut).
pub(crate) fn shader_style(transition: &model::Transition) -> Option<(u8, u8)> {
    use model::{Direction, TransitionKind};
    let kind = match transition.kind {
        TransitionKind::None => return None,
        TransitionKind::Fade => 0,
        TransitionKind::Card => 1,
        TransitionKind::Wipe => 2,
        TransitionKind::Block => 3,
        TransitionKind::Push => 4,
        TransitionKind::Confetti => 5,
    };
    let direction = match transition.direction {
        Direction::Left => 0,
        Direction::Right => 1,
        Direction::Up => 2,
        Direction::Down => 3,
    };
    Some((kind, direction))
}

/// How an output goes to `wanted`: the shader's numbers (`None`: a cut)
/// and how long. A screen's own transition (ADR-0010) replaces every
/// other; otherwise a slide comes in with `slide_transition` (its own or
/// its deck's) and black fades. An `edited` slide on screen always cuts.
pub(crate) fn transition_into(
    wanted: Content,
    edited: bool,
    slide_transition: model::Transition,
    screen_transition: Option<model::Transition>,
) -> (Option<(u8, u8)>, Duration) {
    let of = |transition: model::Transition| {
        (
            shader_style(&transition),
            Duration::from_millis(u64::from(transition.duration())),
        )
    };
    match (wanted, screen_transition) {
        (Content::Slide { .. }, _) if edited => (None, Duration::ZERO),
        (_, Some(transition)) => of(transition),
        (Content::Slide { .. }, None) => of(slide_transition),
        (Content::Black, None) => (Some((0, 0)), crate::app::presentation::FADE),
    }
}

/// Whether going from `showing` to `wanted` keeps the same slide on
/// screen: an edit of the live slide, which cuts instead of playing a
/// transition. Versions from `loaded_version` on are edits of the same
/// presentation.
pub(crate) fn same_slide(showing: Option<Content>, wanted: Content, loaded_version: u64) -> bool {
    matches!(
        (showing, wanted),
        (
            Some(Content::Slide { presentation_version, index: shown }),
            Content::Slide { index, .. },
        ) if shown == index && presentation_version >= loaded_version
    )
}

#[cfg(test)]
#[path = "../../tests/unit/app/transition.rs"]
mod tests;
