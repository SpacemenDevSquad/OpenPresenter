use crate::slides::props::{PropTransition, Props};
use protocol::Command;
use std::time::{Duration, Instant};

fn show(prop: i64, display: Option<&str>) -> Command {
    Command::ShowProp {
        prop,
        design: Box::new(model::Design::new("Logo")),
        display: display.map(String::from),
    }
}

fn hide(prop: i64, display: Option<&str>) -> Command {
    Command::HideProp {
        prop,
        display: display.map(String::from),
    }
}

fn on(props: &Props, label: &str) -> bool {
    props.iter().next().is_some_and(|shown| shown.on(label))
}

#[test]
fn a_prop_shows_where_it_was_put() {
    let mut props = Props::default();
    assert!(props.apply(&show(1, Some("Front"))));
    assert!(on(&props, "Front"));
    assert!(!on(&props, "Back"));
    props.apply(&show(1, None));
    assert!(on(&props, "Back"), "every display now");
    props.apply(&hide(1, Some("Back")));
    assert!(on(&props, "Front"));
    assert!(!on(&props, "Back"), "every display but that one");
    props.apply(&hide(1, None));
    assert!(!on(&props, "Front"));
    assert!(!props.apply(&hide(9, None)), "a prop never shown");
}

#[test]
fn remove_all_props_takes_every_one_off() {
    let mut props = Props::default();
    props.apply(&show(1, None));
    props.apply(&show(2, Some("Front")));
    assert!(props.apply(&Command::HideAllProps));
    assert!(props.iter().all(|shown| !shown.on("Front")));
    assert!(
        !props.apply(&Command::HideAllProps),
        "nothing left to take off"
    );
}

#[test]
fn a_prop_comes_on_and_goes_off_from_where_it_is() {
    let start = Instant::now();
    let card = model::Transition {
        kind: model::TransitionKind::Card,
        duration_ms: 500,
        direction: model::Direction::Up,
    };
    let mut prop = PropTransition::new(1, start);
    assert_eq!(prop.amount(start), 0.0);
    prop.turn(true, card, start);
    assert_eq!(prop.transition, card);
    let half = start + Duration::from_millis(250);
    assert!((prop.amount(half) - 0.5).abs() < 0.01);
    assert!(prop.running(half));
    // Taken off halfway: it goes back from there.
    prop.turn(false, card, half);
    assert!((prop.amount(half) - 0.5).abs() < 0.01);
    assert_eq!(prop.amount(half + Duration::from_secs(1)), 0.0);
    assert!(!prop.running(half + Duration::from_secs(1)));
}

#[test]
fn a_prop_with_no_transition_cuts_on_and_off() {
    let start = Instant::now();
    let none = model::Transition {
        kind: model::TransitionKind::None,
        ..model::PROP_TRANSITION
    };
    let mut prop = PropTransition::new(1, start);
    prop.turn(true, none, start);
    assert_eq!(prop.amount(start), 1.0);
    assert!(!prop.running(start));
    prop.turn(false, none, start);
    assert_eq!(prop.amount(start), 0.0);
}
