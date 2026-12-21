use super::{Direction, Transition, TransitionKind};

#[test]
fn none_takes_no_time_and_others_are_capped() {
    assert_eq!(Transition::default().kind, TransitionKind::None);
    assert_eq!(Transition::default().duration(), 0);
    let push = Transition {
        kind: TransitionKind::Push,
        duration_ms: 60_000,
        direction: Direction::Up,
    };
    assert_eq!(push.duration(), crate::MAX_FADE_MS);
    assert!(TransitionKind::Push.has_direction());
    assert!(!TransitionKind::Fade.has_direction());
    assert!(!TransitionKind::Confetti.has_direction());
    assert_eq!(TransitionKind::ALL.last(), Some(&TransitionKind::Confetti));
}
