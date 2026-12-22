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
    assert_eq!(transition.amount(start), 0.0);
    assert!((transition.amount(start + Duration::from_millis(100)) - 0.25).abs() < 1e-6);
    assert_eq!(transition.amount(start + Duration::from_secs(1)), 1.0);
    let cut = Transition {
        started: start,
        duration: Duration::ZERO,
    };
    assert_eq!(cut.amount(start), 1.0, "0 is a cut");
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

#[test]
fn a_screens_transition_replaces_the_slides_and_the_fade_to_black() {
    use crate::app::transition::transition_into;
    use model::{Direction, TransitionKind};
    let slide = Content::Slide {
        presentation_version: 1,
        index: 2,
    };
    let push = model::Transition {
        kind: TransitionKind::Push,
        duration_ms: 800,
        direction: Direction::Up,
    };
    let wipe = model::Transition {
        kind: TransitionKind::Wipe,
        duration_ms: 300,
        direction: Direction::Left,
    };
    // Without a screen's: the slide's, and a fade to black.
    assert_eq!(
        transition_into(slide, false, push, None),
        (Some((4, 2)), Duration::from_millis(800))
    );
    assert_eq!(
        transition_into(Content::Black, false, push, None),
        (Some((0, 0)), crate::app::presentation::FADE)
    );
    // With one: it, both ways.
    let with_wipe = (Some((2, 0)), Duration::from_millis(300));
    assert_eq!(transition_into(slide, false, push, Some(wipe)), with_wipe);
    assert_eq!(
        transition_into(Content::Black, false, push, Some(wipe)),
        with_wipe
    );
    // An edit of the slide on screen still cuts.
    assert_eq!(
        transition_into(slide, true, push, Some(wipe)),
        (None, Duration::ZERO)
    );
}
