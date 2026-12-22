use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    FORWARD, IF, IS, SET_TEXT, TEXT_OVAL, WHEN_CHANGES, named_kind, set_kind,
};
use crate::controller::macros::canvas::sizes::CONDITION_LEFT;
use model::{Block, Input, Side, VariableKind, VariableValue};

/// A canvas with a "set" block for a number variable, and "forward 1
/// slides" on its own. Returns the canvas and the two ids.
fn number_and_forward() -> (Canvas, usize, usize) {
    let mut canvas = Canvas::default();
    let set = canvas.start_new(set_kind(VariableKind::Number), 100.0, 100.0);
    canvas.give_fresh_name(set);
    canvas.drop(false);
    let forward = canvas.start_new(FORWARD, 100.0, 400.0);
    canvas.drop(false);
    (canvas, set, forward)
}

/// Drags a copy of the variable out of "set" block `set` and lets it go
/// over place `place` of block `into`. Returns the copy's id.
fn drop_copy(canvas: &mut Canvas, set: usize, into: usize, place: usize) -> usize {
    assert!(canvas.detach(set, 0, 0.0, 0.0), "the name gives a copy");
    let copy = canvas.dragging[0].blocks[0];
    canvas.hover(into, place, true);
    canvas.drop(false);
    copy
}

#[test]
fn each_new_set_block_names_a_new_variable() {
    let mut canvas = Canvas::default();
    let first = canvas.start_new(SET_TEXT, 0.0, 0.0);
    canvas.give_fresh_name(first);
    canvas.drop(false);
    let second = canvas.start_new(SET_TEXT, 0.0, 200.0);
    canvas.give_fresh_name(second);
    canvas.drop(false);
    assert_eq!(canvas.variable_name(first), Some("my variable"));
    assert_eq!(canvas.variable_name(second), Some("my variable 2"));
}

#[test]
fn a_copy_of_the_oval_goes_into_a_count_and_comes_back_out() {
    let (mut canvas, set, forward) = number_and_forward();
    let copy = drop_copy(&mut canvas, set, forward, 0);
    assert_eq!(
        canvas.variable_name(set),
        Some("my variable"),
        "the set block keeps it"
    );
    assert_eq!(canvas.kinds[copy], named_kind(VariableKind::Number));
    assert_eq!(
        canvas.to_block(forward),
        Block::Forward {
            slides: Input::Variable("my variable".into())
        }
    );
    // Pulled out again: the count it had comes back.
    assert!(canvas.detach(forward, 0, 0.0, 0.0));
    canvas.drop(false);
    assert_eq!(
        canvas.to_block(forward),
        Block::Forward {
            slides: Input::Set(1)
        }
    );
}

#[test]
fn a_text_oval_does_not_fit_a_count() {
    let mut canvas = Canvas::default();
    let forward = canvas.start_new(FORWARD, 100.0, 400.0);
    canvas.drop(false);
    let oval = canvas.start_new(TEXT_OVAL, 0.0, 0.0);
    canvas.hover(forward, 0, true);
    canvas.drop(false);
    assert!(!canvas.deleted[oval], "it stays on the canvas");
    assert_eq!(
        canvas.to_block(forward),
        Block::Forward {
            slides: Input::Set(1)
        }
    );
}

#[test]
fn renaming_renames_every_copy() {
    let (mut canvas, set, forward) = number_and_forward();
    drop_copy(&mut canvas, set, forward, 0);
    let loose = {
        assert!(canvas.detach(set, 0, 300.0, 300.0));
        let copy = canvas.dragging[0].blocks[0];
        canvas.drop(false);
        copy
    };
    assert!(canvas.set_value(set, 0, " count "));
    assert_eq!(canvas.variable_name(loose), Some("count"));
    assert_eq!(
        canvas.to_block(forward),
        Block::Forward {
            slides: Input::Variable("count".into())
        }
    );
    assert!(!canvas.set_value(set, 0, "  "), "an empty name is refused");
}

#[test]
fn changing_the_kind_changes_its_copies_and_starts_the_value_again() {
    let (mut canvas, set, _) = number_and_forward();
    assert!(canvas.set_value(set, 1, "2.50"));
    assert!(canvas.detach(set, 0, 300.0, 300.0));
    let copy = canvas.dragging[0].blocks[0];
    canvas.drop(false);
    assert!(canvas.set_variable_kind(set, VariableKind::Display));
    assert_eq!(canvas.kinds[copy], named_kind(VariableKind::Display));
    assert_eq!(
        canvas.to_block(set),
        Block::SetVariable {
            name: "my variable".into(),
            value: VariableValue::Display(Input::Set(String::new())),
        }
    );
    assert!(!canvas.set_variable_kind(set, VariableKind::Display));
}

#[test]
fn a_number_is_kept_as_typed_or_not_at_all() {
    let (mut canvas, set, _) = number_and_forward();
    assert!(canvas.set_value(set, 1, " 2.50 "));
    assert!(!canvas.set_value(set, 1, "lots"));
    assert_eq!(
        canvas.to_block(set),
        Block::SetVariable {
            name: "my variable".into(),
            value: VariableValue::Number(Input::Set("2.5".into())),
        }
    );
}

#[test]
fn is_takes_a_variable_on_one_side_and_typed_text_on_the_other() {
    let (mut canvas, set, _) = number_and_forward();
    let check = canvas.start_new(IS, 100.0, 600.0);
    canvas.drop(false);
    drop_copy(&mut canvas, set, check, 0);
    assert!(canvas.set_value(check, 1, "3"));
    let condition = model::Condition {
        left: Some(Side::Named("my variable".into())),
        right: Some(Side::Typed("3".into())),
        negated: false,
        timer: None,
    };
    assert_eq!(canvas.to_block(check), Block::Compare(condition.clone()));
    // In an "if", the typed side can still be typed into.
    let branch = canvas.start_new(IF, 100.0, 800.0);
    canvas.drop(false);
    let moved = canvas.start_new(IS, 0.0, 0.0);
    canvas.set_values(moved, canvas_values(&canvas, check));
    canvas.hover(branch, 0, true);
    canvas.drop(false);
    assert!(canvas.set_value(branch, CONDITION_LEFT + 1, "4"));
    let Block::If {
        condition: Some(inside),
        ..
    } = canvas.to_block(branch)
    else {
        panic!("an if with a condition");
    };
    assert_eq!(inside.right, Some(Side::Typed("4".into())));
}

/// Block `id`'s values, to give another block.
fn canvas_values(
    canvas: &Canvas,
    id: usize,
) -> [crate::controller::macros::canvas::values::Value; 2] {
    let block = canvas.to_block(id);
    let mut copy = Canvas::default();
    let new = copy.add_block(&block);
    copy.values[new].clone()
}

#[test]
fn when_it_changes_takes_any_variable() {
    let mut canvas = Canvas::default();
    let set = canvas.start_new(set_kind(VariableKind::Screen), 0.0, 0.0);
    canvas.drop(false);
    let hat = canvas.start_new(WHEN_CHANGES, 0.0, 300.0);
    canvas.drop(false);
    drop_copy(&mut canvas, set, hat, 0);
    assert_eq!(
        canvas.to_block(hat),
        Block::WhenVariableChanges {
            variable: Some("my variable".into())
        }
    );
    // Laid out again from what was saved, it shows the same.
    let saved = canvas.to_stacks();
    let again = Canvas::from_stacks(&saved, Vec::new());
    assert_eq!(again.to_stacks(), saved);
}
