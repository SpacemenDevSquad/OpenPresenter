use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{CLEAR, FORWARD, WHEN_MACRO_RUNS};
use crate::controller::macros::canvas::test_support::canvas;

#[test]
fn a_block_dropped_under_another_snaps_on() {
    let canvas = canvas();
    assert_eq!(canvas.stacks.len(), 1, "snapped into one stack");
    assert_eq!(canvas.stacks[0].blocks, vec![0, 1]);
    let places = canvas.places();
    assert_eq!((places[1].x, places[1].y), (100.0, 164.0), "under the hat");
    assert_eq!(places[1].value, "1");
}

#[test]
fn far_away_a_block_starts_its_own_stack() {
    let mut canvas = canvas();
    canvas.start_new(CLEAR, 500.0, 500.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks.len(), 2);
}

#[test]
fn dragging_a_block_takes_the_ones_under_it() {
    let mut canvas = canvas();
    canvas.start_new(CLEAR, 100.0, 212.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks[0].blocks, vec![0, 1, 2]);
    assert!(canvas.start_drag(1));
    canvas.drag_to(600.0, 600.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks[0].blocks, vec![0]);
    assert_eq!(canvas.stacks[1].blocks, vec![1, 2]);
    assert_eq!((canvas.stacks[1].x, canvas.stacks[1].y), (600.0, 600.0));
}

#[test]
fn hat_blocks_stay_on_top() {
    let mut canvas = canvas();
    canvas.start_new(WHEN_MACRO_RUNS, 100.0, 212.0);
    assert!(canvas.ghost().is_none());
    canvas.drop(false);
    assert_eq!(canvas.stacks.len(), 2);
    canvas.start_new(CLEAR, 100.0, 52.0);
    assert!(canvas.ghost().is_none());
}

#[test]
fn a_block_snaps_on_top_of_a_stack() {
    let mut canvas = Canvas::default();
    canvas.start_new(CLEAR, 300.0, 300.0);
    canvas.drop(false);
    canvas.start_new(FORWARD, 302.0, 250.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks[0].blocks, vec![1, 0]);
    assert_eq!(canvas.stacks[0].y, 252.0, "the stack grows upward");
}

#[test]
fn dropped_on_the_palette_blocks_are_deleted() {
    let mut canvas = canvas();
    assert!(canvas.start_drag(0));
    canvas.drop(true);
    assert!(canvas.stacks.is_empty());
    assert!(canvas.places().iter().all(|place| !place.shown));
}
