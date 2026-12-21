use super::{ShownTransition, TransitionChange};
use model::{Direction, Transition, TransitionKind};

#[test]
fn changes_set_the_kind_time_and_direction() {
    let mut transition = Transition::default();
    assert!(TransitionChange::Kind(5).apply(&mut transition));
    assert_eq!(transition.kind, TransitionKind::Push);
    assert!(TransitionChange::Time("1,5 s".into()).apply(&mut transition));
    assert_eq!(transition.duration_ms, 1500);
    assert!(TransitionChange::Step(-1).apply(&mut transition));
    assert_eq!(transition.duration_ms, 1400);
    assert!(TransitionChange::Direction(3).apply(&mut transition));
    assert_eq!(transition.direction, Direction::Down);
    // Text that isn't a number, or a place off the menu, changes nothing.
    assert!(!TransitionChange::Time("soon".into()).apply(&mut transition));
    assert!(!TransitionChange::Kind(9).apply(&mut transition));
    let shown = ShownTransition::of(&transition);
    assert_eq!(
        (shown.kind, shown.time.as_str(), shown.direction),
        (5, "1.4", 3)
    );
}
