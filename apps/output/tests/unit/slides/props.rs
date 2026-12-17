use crate::slides::props::{PropFade, Props};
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
fn a_prop_fades_on_and_off_from_where_it_is() {
    let start = Instant::now();
    let mut fade = PropFade::new(1, start);
    assert_eq!(fade.opacity(start), 0.0);
    fade.turn(true, Duration::from_millis(500), start);
    let half = start + Duration::from_millis(250);
    assert!((fade.opacity(half) - 0.5).abs() < 0.01);
    assert!(fade.fading(half));
    // Taken off halfway: it fades out from there.
    fade.turn(false, Duration::from_millis(500), half);
    assert!((fade.opacity(half) - 0.5).abs() < 0.01);
    assert_eq!(fade.opacity(half + Duration::from_secs(1)), 0.0);
}
