use super::{choose_does, new_trigger, trigger_row};
use database::{Keyed, KeyedEntry};
use model::{SlideAction, TimerAction};

fn entry(id: i64, key: i64, name: &str) -> KeyedEntry {
    KeyedEntry {
        id,
        key,
        name: name.into(),
    }
}

#[test]
fn a_chosen_prop_shows_and_a_timer_starts_until_changed() {
    let mut prop = new_trigger(Keyed::Prop, entry(4, 77, "Logo"));
    assert_eq!(
        prop,
        SlideAction::Prop {
            key: 77,
            name: "Logo".into(),
            show: true
        }
    );
    choose_does(&mut prop, 1);
    assert!(matches!(prop, SlideAction::Prop { show: false, .. }));

    let mut timer = new_trigger(Keyed::Timer, entry(1, 5, "Countdown"));
    assert!(matches!(
        timer,
        SlideAction::Timer {
            does: TimerAction::Start,
            ..
        }
    ));
    choose_does(&mut timer, 2);
    assert!(matches!(
        timer,
        SlideAction::Timer {
            does: TimerAction::Reset,
            ..
        }
    ));
    choose_does(&mut timer, 9);
    assert!(
        matches!(
            timer,
            SlideAction::Timer {
                does: TimerAction::Reset,
                ..
            }
        ),
        "a choice the menu doesn't have changes nothing"
    );

    let mut run = new_trigger(Keyed::Macro, entry(2, 8, "Walk-in"));
    let before = run.clone();
    choose_does(&mut run, 1);
    assert_eq!(run, before);
}

#[test]
fn a_trigger_shows_its_current_name_or_its_old_one_marked_missing() {
    let lists = [
        vec![entry(1, 10, "Walk-in")],
        vec![entry(2, 20, "Logo (new)")],
        vec![],
    ];
    let prop = trigger_row(
        &SlideAction::Prop {
            key: 20,
            name: "Logo".into(),
            show: false,
        },
        &lists,
    );
    assert_eq!(
        (prop.kind, prop.name.as_str(), prop.missing, prop.does),
        (1, "Logo (new)", false, 1)
    );
    // A key from another library, even one matching a macro's row id.
    let foreign = trigger_row(
        &SlideAction::Macro {
            key: 1,
            name: "Their macro".into(),
        },
        &lists,
    );
    assert_eq!(
        (foreign.name.as_str(), foreign.missing),
        ("Their macro", true)
    );
    let timer = trigger_row(
        &SlideAction::Timer {
            key: 30,
            name: "Countdown".into(),
            does: TimerAction::Stop,
        },
        &lists,
    );
    assert_eq!((timer.kind, timer.missing, timer.does), (2, true, 1));
}
