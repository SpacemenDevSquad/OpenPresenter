use crate::app::content::image::Content;
use crate::app::transition::{Transition, same_slide, shader_style};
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
    assert_eq!(of(TransitionKind::Confetti, Direction::Left), Some((5, 0)));
}

#[test]
fn only_an_edit_of_the_slide_on_screen_is_the_same_slide() {
    let slide = |presentation_version, index| Content::Slide {
        presentation_version,
        index,
    };
    // Version 3 was loaded; 4 is an edit of it.
    assert!(same_slide(Some(slide(3, 2)), slide(4, 2), 3), "edited");
    assert!(!same_slide(Some(slide(4, 1)), slide(4, 2), 3), "next slide");
    assert!(
        !same_slide(Some(slide(2, 2)), slide(3, 2), 3),
        "another presentation"
    );
    assert!(
        !same_slide(Some(Content::Black), slide(4, 2), 3),
        "from black"
    );
    assert!(
        !same_slide(Some(slide(4, 2)), Content::Black, 3),
        "to black"
    );
    assert!(!same_slide(None, slide(4, 2), 3), "nothing shown yet");
}
