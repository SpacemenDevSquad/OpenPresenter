use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    ADD_TIME, BLACK, IF, IS_NOT, JOIN, SET_CLASS_TEXT, TIMER, TIMER_DONE, VARIABLE_DISPLAY,
    VARIABLE_PROP, VARIABLE_SCREEN,
};
use crate::controller::macros::canvas::sizes::CONDITION_LEFT;
use crate::controller::macros::canvas::values::{Choice, Value};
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
        left: Some(model::Side::Variable(model::Variable::Prop(Some(7)))),
        right: Some(model::Side::Variable(model::Variable::Display(
            "Front".into(),
        ))),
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

/// A timer block dragged out of the palette, with the library's timer
/// `timer` chosen.
fn timer_block(canvas: &mut Canvas, timer: i64) -> usize {
    let id = canvas.start_new(TIMER, 0.0, 0.0);
    assert_eq!(canvas.menu_of(id, 0), Some(Some(Choice::Timer)));
    assert!(canvas.set_choice(id, 0, Value::Timer(Some(timer))));
    id
}

#[test]
fn timers_are_chosen_from_a_menu_or_dropped_into_blocks() {
    let mut canvas = Canvas::default();
    // A timer block's own menu, and one in a block's timer place.
    let add = canvas.add(ADD_TIME);
    assert_eq!(canvas.menu_of(add, 1), Some(Some(Choice::Timer)));
    assert!(canvas.set_choice(add, 1, Value::Timer(Some(4))));
    assert_eq!(canvas.places()[add].value2, "4");
    // A timer block dropped in takes its place.
    let timer = timer_block(&mut canvas, 7);
    canvas.hover(add, 1, true);
    canvas.drop(false);
    assert!(canvas.deleted[timer]);
    assert_eq!(
        canvas.to_block(add),
        Block::AddTime {
            time: "1:00".into(),
            timer: Some(7).into()
        }
    );
    // Pulled back out, it is a timer block again.
    assert!(canvas.detach(add, 1, 0.0, 0.0));
    assert_eq!(canvas.values[add][1], Value::Timer(None));
    let pulled = *canvas.dragging[0].blocks.first().expect("pulled out");
    assert_eq!(canvas.to_block(pulled), Block::Timer { timer: Some(7) });
}

#[test]
fn text_takes_typed_words_a_timer_or_a_join() {
    let mut canvas = Canvas::default();
    let join = canvas.start_new(JOIN, 300.0, 300.0);
    canvas.drop(false);
    canvas.set_value(join, 0, "Starts in");
    timer_block(&mut canvas, 3);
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
                    model::TextValue::Timer { timer: Some(3) }
                ))
            }
        }
    );
    assert_eq!(canvas.places()[text].value2, "join Starts in 3");
    assert_eq!(canvas.places()[text].value2_kind, JOIN);
    // Typed text is still typed.
    let plain = canvas.add(SET_CLASS_TEXT);
    assert!(canvas.set_value(plain, 1, "Welcome"));
    assert_eq!(canvas.places()[plain].value2_kind, -1);
}

#[test]
fn timer_checks_go_into_ifs_and_timers_stand_alone() {
    let mut canvas = Canvas::default();
    canvas.start_new(IF, 100.0, 100.0);
    canvas.drop(false);
    let check = canvas.start_new(TIMER_DONE, 0.0, 0.0);
    canvas.hover(0, 0, true);
    canvas.drop(false);
    assert!(canvas.deleted[check]);
    // A timer into the check, now in the "if".
    timer_block(&mut canvas, 2);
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
            timer: Some(2).into(),
            running: false
        })
    );
    let shown = canvas.places()[0].condition.clone().expect("shown");
    assert_eq!((shown.timer_check, shown.left.as_str()), (0, "2"));
    // Nothing snaps under a timer block, nor it under anything.
    let mut canvas = Canvas::default();
    canvas.start_new(BLACK, 100.0, 100.0);
    canvas.drop(false);
    canvas.start_new(TIMER, 100.0, 148.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks.len(), 2);
}
