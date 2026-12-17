use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    BLACK, COUNT_UNTIL_KEEP, CREATE_TIMER, IF, IS_NOT, JOIN, SET_CLASS_TEXT, TIMER_DONE,
    VARIABLE_DISPLAY, VARIABLE_PROP, VARIABLE_SCREEN,
};
use crate::controller::macros::canvas::sizes::CONDITION_LEFT;
use crate::controller::macros::canvas::values::Value;
use model::Block;

#[test]
fn variables_go_into_is_blocks_and_is_blocks_into_ifs() {
    let mut canvas = Canvas::default();
    // An "if" on the canvas.
    canvas.start_new(IF, 100.0, 100.0);
    canvas.drop(false);
    // An "is not" block let go over the "if"'s condition goes in.
    canvas.start_new(IS_NOT, 150.0, 110.0);
    canvas.hover(0, 0, true);
    canvas.drop(false);
    assert_eq!(canvas.stacks.len(), 1, "it went in, not onto the canvas");
    // A prop variable into its left side, a display into its right.
    let prop = canvas.start_new(VARIABLE_PROP, 0.0, 0.0);
    canvas.set_choice(prop, 0, Value::Prop(Some(7)));
    canvas.hover(0, CONDITION_LEFT, true);
    canvas.drop(false);
    let display = canvas.start_new(VARIABLE_DISPLAY, 0.0, 0.0);
    canvas.set_choice(display, 0, Value::Display("Front".into()));
    canvas.hover(0, CONDITION_LEFT + 1, true);
    canvas.drop(false);
    let condition = model::Condition {
        left: Some(model::Variable::Prop(Some(7))),
        right: Some(model::Variable::Display("Front".into())),
        negated: true,
        timer: None,
    };
    assert_eq!(
        canvas.to_block(0),
        Block::If {
            condition: Some(condition.clone()),
            body: Vec::new()
        }
    );
    let shown = canvas.places()[0].condition.clone().expect("a condition");
    assert_eq!(
        (shown.left_kind, shown.right.as_str()),
        (VARIABLE_PROP, "Front")
    );
    // Pulled out again: the display becomes a block of its own.
    assert!(canvas.detach(0, CONDITION_LEFT + 1, 300.0, 300.0));
    canvas.drop(false);
    assert_eq!(canvas.stacks.len(), 2);
    assert_eq!(
        canvas.to_block(canvas.stacks[1].blocks[0]),
        Block::Variable(model::Variable::Display("Front".into()))
    );
    // A variable doesn't go where it doesn't fit (an "if"'s condition).
    let other = canvas.start_new(VARIABLE_SCREEN, 0.0, 0.0);
    canvas.hover(0, 0, true);
    canvas.drop(false);
    assert!(!canvas.deleted[other], "left on the canvas");
}

#[test]
fn timers_are_dragged_out_of_create_timer_and_dropped_into_blocks() {
    let mut canvas = Canvas::default();
    let create = canvas.add(CREATE_TIMER);
    canvas.set_value(create, 0, "service");
    // Dragging the timer out of "create timer" makes a copy; it stays.
    assert!(canvas.detach(create, 1, 0.0, 0.0));
    let copy = *canvas.dragging[0].blocks.first().expect("a copy");
    assert_eq!(
        canvas.to_block(copy),
        Block::TimerName {
            name: "service".into()
        }
    );
    assert_eq!(canvas.values[create][1], Value::TimerSource);
    // Into a countdown's timer place.
    let count = canvas.add(COUNT_UNTIL_KEEP);
    canvas.hover(count, 0, true);
    canvas.drop(false);
    assert_eq!(
        canvas.to_block(count),
        Block::CountDown {
            timer: Some("service".into()),
            time: "11:00 AM".into(),
            until: true,
            keep_going: true
        }
    );
    // Renaming the timer renames it where it is used.
    canvas.set_value(create, 0, "doors");
    assert_eq!(canvas.values[count][0], Value::Timer(Some("doors".into())));
    // Pulled back out of the countdown.
    assert!(canvas.detach(count, 0, 0.0, 0.0));
    assert_eq!(canvas.values[count][0], Value::Timer(None));
}

#[test]
fn text_takes_typed_words_a_timer_or_a_join() {
    let mut canvas = Canvas::default();
    let create = canvas.add(CREATE_TIMER);
    canvas.set_value(create, 0, "service");
    let join = canvas.start_new(JOIN, 300.0, 300.0);
    canvas.drop(false);
    canvas.set_value(join, 0, "Starts in");
    assert!(canvas.detach(create, 1, 0.0, 0.0));
    canvas.hover(join, 1, true);
    canvas.drop(false);
    let text = canvas.add(SET_CLASS_TEXT);
    canvas.set_value(text, 0, "clock");
    // The join into the class block's text.
    canvas.press(join, false);
    assert!(canvas.start_drag(join));
    canvas.hover(text, 1, true);
    canvas.drop(false);
    assert_eq!(
        canvas.to_block(text),
        Block::SetClassText {
            class: "clock".into(),
            text: model::TextValue::Join {
                join: Box::new((
                    "Starts in".into(),
                    model::TextValue::Timer {
                        timer: "service".into()
                    }
                ))
            }
        }
    );
    assert_eq!(canvas.places()[text].value2, "join Starts in service");
    assert_eq!(canvas.places()[text].value2_kind, JOIN);
    // Typed text is still typed.
    let plain = canvas.add(SET_CLASS_TEXT);
    assert!(canvas.set_value(plain, 1, "Welcome"));
    assert_eq!(canvas.places()[plain].value2_kind, -1);
}

#[test]
fn timer_checks_go_into_ifs_and_create_timer_stands_alone() {
    let mut canvas = Canvas::default();
    canvas.start_new(IF, 100.0, 100.0);
    canvas.drop(false);
    let check = canvas.start_new(TIMER_DONE, 0.0, 0.0);
    canvas.hover(0, 0, true);
    canvas.drop(false);
    assert!(canvas.deleted[check]);
    // A timer into the check, now in the "if".
    let create = canvas.add(CREATE_TIMER);
    canvas.set_value(create, 0, "service");
    assert!(canvas.detach(create, 1, 0.0, 0.0));
    canvas.hover(0, CONDITION_LEFT, true);
    canvas.drop(false);
    let Block::If {
        condition: Some(condition),
        ..
    } = canvas.to_block(0)
    else {
        panic!("an if with a condition");
    };
    assert_eq!(
        condition.timer,
        Some(model::TimerCondition {
            timer: Some("service".into()),
            running: false
        })
    );
    assert_eq!(
        canvas.places()[0]
            .condition
            .as_ref()
            .map(|shown| shown.timer_check),
        Some(0)
    );
    // Nothing snaps under "create timer".
    let mut canvas = Canvas::default();
    canvas.start_new(CREATE_TIMER, 100.0, 100.0);
    canvas.drop(false);
    canvas.start_new(BLACK, 100.0, 164.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks.len(), 2);
}
