use crate::controller::macros::canvas::kinds::CLEAR;
use crate::controller::macros::canvas::test_support::canvas;
use model::Block;

#[test]
fn selected_blocks_move_together() {
    let mut canvas = canvas();
    canvas.start_new(CLEAR, 500.0, 500.0);
    canvas.drop(false);
    canvas.press(1, false);
    canvas.press(2, true);
    assert!(canvas.start_drag(2));
    canvas.drag_to(600.0, 700.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks[0].blocks, vec![0], "the hat stays");
    let places = canvas.places();
    assert_eq!(
        (places[2].x, places[2].y),
        (600.0, 700.0),
        "the grabbed one"
    );
    assert_eq!((places[1].x, places[1].y), (200.0, 364.0), "moved as far");
}

#[test]
fn a_box_selects_the_blocks_it_touches() {
    let mut canvas = canvas();
    canvas.widths = vec![180.0, 100.0];
    canvas.select_in((150.0, 180.0), (190.0, 190.0), false);
    assert_eq!(canvas.selected, vec![1]);
    canvas.select_in((250.0, 120.0), (260.0, 200.0), false);
    assert_eq!(canvas.selected, vec![0]);
    canvas.select_in((0.0, 0.0), (1000.0, 1000.0), true);
    assert_eq!(canvas.selected, vec![0, 1]);
}

#[test]
fn copied_blocks_paste_beside_the_originals() {
    let mut canvas = canvas();
    canvas.press(0, false);
    canvas.press(1, true);
    let copied = canvas.copy_selected();
    assert_eq!(
        copied,
        vec![(
            100.0,
            100.0,
            vec![Block::WhenMacroRuns, Block::Forward { slides: 1.into() }]
        )]
    );
    canvas.paste(&copied, 24.0);
    assert_eq!((canvas.stacks[1].x, canvas.stacks[1].y), (124.0, 124.0));
    assert_eq!(canvas.selected, vec![2, 3], "the copies are selected");
}
