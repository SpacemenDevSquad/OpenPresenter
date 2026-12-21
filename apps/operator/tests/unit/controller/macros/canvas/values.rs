use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    BACK_DECKS, BLACK_DISPLAY, FORWARD, SET_CLASS_TEXT, SET_MONITOR_VOLUME, SET_SCREEN,
    SHOW_PROP_ON, START_MACRO_AND_WAIT, VARIABLE_DISPLAY, WAIT,
};
use crate::controller::macros::canvas::values::{Choice, Value, tenths_text};
use model::Block;

#[test]
fn values_are_kept_within_their_limits() {
    let mut canvas = Canvas::default();
    let forward = canvas.add(FORWARD);
    let wait = canvas.add(WAIT);
    let black = canvas.add(BLACK_DISPLAY);
    assert!(canvas.set_value(forward, 0, "4"));
    assert_eq!(canvas.places()[forward].value, "4");
    canvas.set_value(forward, 0, "0");
    assert_eq!(canvas.places()[forward].value, "1", "at least one slide");
    assert!(!canvas.set_value(forward, 0, "lots"), "not a number: kept");
    assert_eq!(canvas.places()[wait].value, "1", "a second to start with");
    canvas.set_value(wait, 0, "2.54");
    assert_eq!(canvas.places()[wait].value, "2.5", "to a tenth");
    canvas.set_value(wait, 0, "0");
    assert_eq!(canvas.places()[wait].value, "0.1");
    assert!(canvas.set_choice(black, 0, Value::Display("SHARP DLP PJ".into())));
    assert!(
        !canvas.set_choice(black, 0, Value::Prop(Some(1))),
        "not a prop place"
    );
    assert_eq!(
        canvas.to_block(black),
        Block::BlackDisplay {
            display: "SHARP DLP PJ".into()
        }
    );
}

#[test]
fn volume_blocks_take_0_to_100_percent_and_are_kept() {
    let stacks = vec![model::BlockStack {
        x: 0,
        y: 0,
        blocks: vec![
            Block::WhenMacroRuns,
            Block::SetOutputVolume { percent: 70.into() },
            Block::SetSlideVolume {
                percent: 100.into(),
            },
        ],
    }];
    let mut canvas = Canvas::from_stacks(&stacks, Vec::new());
    assert_eq!(canvas.to_stacks(), stacks);
    assert!(canvas.set_value(1, 0, "0%"));
    assert!(canvas.set_value(2, 0, "20"));
    assert!(canvas.set_value(2, 0, "150"), "at most 100");
    assert!(!canvas.set_value(2, 0, "loud"), "not a number: kept");
    assert_eq!(
        canvas.to_stacks()[0].blocks[1..],
        [
            Block::SetOutputVolume { percent: 0.into() },
            Block::SetSlideVolume {
                percent: 100.into()
            }
        ]
    );
    let new = canvas.add(SET_MONITOR_VOLUME);
    assert_eq!(canvas.values[new][0], Value::Percent(100), "100% to start");
}

#[test]
fn prop_and_macro_blocks_keep_what_was_chosen() {
    let mut canvas = Canvas::default();
    let overlay = canvas.add(SHOW_PROP_ON);
    assert_eq!(canvas.menu_of(overlay, 0), Some(Some(Choice::Prop)));
    assert_eq!(canvas.menu_of(overlay, 1), Some(None), "a display");
    canvas.set_choice(overlay, 0, Value::Prop(Some(7)));
    canvas.set_choice(overlay, 1, Value::Display("Front".into()));
    let start = canvas.add(START_MACRO_AND_WAIT);
    canvas.set_choice(start, 0, Value::Macro(Some(3)));
    assert_eq!(
        canvas.to_block(overlay),
        Block::ShowPropOn {
            prop: Some(7).into(),
            display: "Front".into()
        }
    );
    assert_eq!(
        canvas.to_block(start),
        Block::StartMacroAndWait { macro_id: Some(3) }
    );
    let names = canvas.places_named(&|choice, id| format!("{choice:?} {id}"), &str::to_string);
    assert_eq!(
        (names[0].value.as_str(), names[0].value2.as_str()),
        ("Prop 7", "Front")
    );
    assert_eq!(names[1].value, "Macro 3");
    // Read back, every block comes out as it went in.
    let block = canvas.to_block(overlay);
    let mut again = Canvas::default();
    let id = again.add_block(&block);
    assert_eq!(again.to_block(id), block);
}

#[test]
fn screen_and_class_blocks_keep_what_was_set() {
    let mut canvas = Canvas::default();
    let screen = canvas.add(SET_SCREEN);
    canvas.set_choice(screen, 0, Value::Display("Front".into()));
    canvas.set_choice(screen, 1, Value::Screen(Some(model::ScreenChoice::Default)));
    let text = canvas.add(SET_CLASS_TEXT);
    assert!(canvas.set_value(text, 0, " title "));
    assert!(canvas.set_value(text, 1, "Good morning"));
    assert_eq!(
        canvas.to_block(screen),
        Block::SetScreen {
            display: "Front".into(),
            screen: Some(model::ScreenChoice::Default).into()
        }
    );
    assert_eq!(
        canvas.to_block(text),
        Block::SetClassText {
            class: "title".into(),
            text: "Good morning".into()
        }
    );
    assert_eq!(canvas.places()[screen].value2, "Default");
    let decks = canvas.add(BACK_DECKS);
    canvas.set_value(decks, 0, "2");
    assert_eq!(canvas.to_block(decks), Block::BackDecks { decks: 2.into() });
}

#[test]
fn a_variable_fills_a_matching_menu() {
    let mut canvas = Canvas::default();
    canvas.start_new(SHOW_PROP_ON, 100.0, 100.0);
    canvas.drop(false);
    let display = canvas.start_new(VARIABLE_DISPLAY, 0.0, 0.0);
    canvas.set_choice(display, 0, Value::Display("Front".into()));
    // Not the prop's place...
    canvas.hover(0, 0, true);
    canvas.drop(false);
    assert!(!canvas.deleted[display]);
    // ...but the display's.
    assert!(canvas.start_drag(display));
    canvas.hover(0, 1, true);
    canvas.drop(false);
    assert_eq!(
        canvas.to_block(0),
        Block::ShowPropOn {
            prop: None.into(),
            display: "Front".into()
        }
    );
}

#[test]
fn seconds_show_to_a_tenth() {
    assert_eq!(tenths_text(10), "1");
    assert_eq!(tenths_text(5), "0.5");
    assert_eq!(tenths_text(25), "2.5");
}
