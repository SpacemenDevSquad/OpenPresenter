use super::{ShownTransition, TransitionChange, overridden};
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

#[test]
fn ticking_the_override_starts_from_the_decks_transition() {
    let deck = Transition {
        kind: TransitionKind::Wipe,
        duration_ms: 700,
        direction: Direction::Up,
    };
    // Ticked: the slide's own starts as the deck's, so nothing changes yet.
    assert_eq!(overridden(None, true, deck), Some(deck));
    // Ticked again (shown again): its own is kept.
    let own = Transition {
        kind: TransitionKind::Card,
        ..deck
    };
    assert_eq!(overridden(Some(own), true, deck), Some(own));
    // Cleared: back to the deck's.
    assert_eq!(overridden(Some(own), false, deck), None);
}

#[test]
fn a_props_menu_has_no_block() {
    let mut transition = model::PROP_TRANSITION;
    // The prop menu's 4 is Push (the deck menu's 4 is Block).
    assert!(
        TransitionChange::Kind(4)
            .made_in_prop_menu()
            .apply(&mut transition)
    );
    assert_eq!(transition.kind, TransitionKind::Push);
    assert_eq!(ShownTransition::of_prop(&transition).kind, 4);
    assert!(
        TransitionChange::Kind(5)
            .made_in_prop_menu()
            .apply(&mut transition)
    );
    assert_eq!(transition.kind, TransitionKind::Confetti);
    assert!(
        !TransitionChange::Kind(6)
            .made_in_prop_menu()
            .apply(&mut transition),
        "off the prop menu"
    );
    // Time and direction are the same in both menus.
    assert_eq!(
        TransitionChange::Direction(2).made_in_prop_menu(),
        TransitionChange::Direction(2)
    );
}
