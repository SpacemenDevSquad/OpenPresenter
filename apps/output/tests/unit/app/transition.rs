use crate::app::transition::{Transition, shader_style};
use std::time::{Duration, Instant};

#[test]
fn transition_progress() {
    let start = Instant::now();
    let transition = Transition {
        started: start,
        duration: Duration::from_millis(400),
    };
    let deck = transition.duration;
    assert_eq!(transition.amount_over(start, deck), 0.0);
    assert!((transition.amount_over(start + Duration::from_millis(100), deck) - 0.25).abs() < 1e-6);
    assert_eq!(
        transition.amount_over(start + Duration::from_secs(1), deck),
        1.0
    );
    // A screen's own, longer fade is still under way.
    let screen = Duration::from_secs(2);
    assert!((transition.amount_over(start + Duration::from_secs(1), screen) - 0.5).abs() < 1e-6);
    assert_eq!(
        transition.amount_over(start, Duration::ZERO),
        1.0,
        "0 is a cut"
    );
}

#[test]
fn deck_transitions_become_the_shaders_numbers() {
    use model::{Direction, TransitionKind};
    let of = |kind, direction| {
        shader_style(&model::Transition {
            kind,
            duration_ms: 500,
            direction,
        })
    };
    assert_eq!(of(TransitionKind::None, Direction::Left), None, "a cut");
    assert_eq!(of(TransitionKind::Fade, Direction::Left), Some((0, 0)));
    assert_eq!(of(TransitionKind::Card, Direction::Right), Some((1, 1)));
    assert_eq!(of(TransitionKind::Wipe, Direction::Up), Some((2, 2)));
    assert_eq!(of(TransitionKind::Block, Direction::Down), Some((3, 3)));
    assert_eq!(of(TransitionKind::Push, Direction::Left), Some((4, 0)));
}
