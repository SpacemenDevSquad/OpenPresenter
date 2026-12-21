use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{BLACK, CLEAR, IF_ELSE, REPEAT};
use crate::controller::macros::canvas::sizes::{BLOCK_HEIGHT, EMPTY_BODY};
use crate::controller::macros::canvas::test_support::canvas;
use model::Block;

#[test]
fn blocks_go_inside_a_repeat_block_and_it_grows() {
    let mut canvas = canvas();
    // "repeat" under "forward": at (100, 212).
    canvas.start_new(REPEAT, 100.0, 212.0);
    canvas.drop(false);
    assert_eq!(canvas.places()[2].body_height, EMPTY_BODY);
    // A block at the top of its body: 16 in, under its top bar.
    canvas.start_new(BLACK, 117.0, 261.0);
    assert!(canvas.ghost().is_some());
    canvas.drop(false);
    assert_eq!(canvas.bodies[2], vec![3]);
    let places = canvas.places();
    assert_eq!((places[3].x, places[3].y), (116.0, 260.0));
    assert_eq!(
        places[2].body_height, BLOCK_HEIGHT,
        "it grew around the block"
    );
    // A block under the "repeat" goes below its foot.
    canvas.start_new(CLEAR, 100.0, 212.0 + 48.0 + 48.0 + 24.0);
    canvas.drop(false);
    assert_eq!(canvas.stacks[0].blocks, vec![0, 1, 2, 4]);
    // Moving the "repeat" takes what is inside it.
    assert!(canvas.start_drag(2));
    canvas.drag_to(700.0, 700.0);
    canvas.drop(false);
    let places = canvas.places();
    assert_eq!((places[3].x, places[3].y), (716.0, 748.0));
    // Saved and read back, with the body.
    let saved = canvas.to_stacks();
    assert_eq!(
        saved[1].blocks,
        vec![
            Block::Repeat {
                times: 3.into(),
                body: vec![Block::Black]
            },
            Block::Clear
        ]
    );
    assert_eq!(Canvas::from_stacks(&saved, Vec::new()).to_stacks(), saved);
}

#[test]
fn deleting_a_block_closes_the_gap() {
    let mut canvas = canvas();
    canvas.start_new(CLEAR, 100.0, 212.0);
    canvas.drop(false);
    canvas.press(1, false);
    assert!(canvas.delete_selected());
    assert_eq!(canvas.stacks[0].blocks, vec![0, 2]);
    assert_eq!(canvas.places()[2].y, 164.0, "moved up");
}

#[test]
fn if_else_blocks_hold_two_stacks() {
    let mut canvas = Canvas::default();
    canvas.start_new(IF_ELSE, 100.0, 100.0);
    canvas.drop(false);
    // The first stack: inside, under the top bar.
    canvas.start_new(BLACK, 116.0, 148.0);
    canvas.drop(false);
    // The second: under the first, past the "else" bar.
    let else_y = 100.0 + 48.0 + 48.0 + 40.0;
    canvas.start_new(CLEAR, 116.0, else_y);
    canvas.drop(false);
    assert_eq!(
        canvas.to_block(0),
        Block::IfElse {
            condition: None,
            body: vec![Block::Black],
            else_body: vec![Block::Clear]
        }
    );
    let saved = canvas.to_stacks();
    assert_eq!(Canvas::from_stacks(&saved, Vec::new()).to_stacks(), saved);
}

#[test]
fn a_block_dragged_back_into_an_if_lines_up_with_its_body() {
    let mut canvas = Canvas::default();
    canvas.start_new(IF_ELSE, 100.0, 100.0);
    canvas.drop(false);
    canvas.start_new(BLACK, 116.0, 148.0);
    canvas.drop(false);
    let else_y = 100.0 + 48.0 + 48.0 + 40.0;
    canvas.start_new(CLEAR, 116.0, else_y);
    canvas.drop(false);
    let black = 1;
    assert_eq!(
        (canvas.places()[black].x, canvas.places()[black].y),
        (116.0, 148.0)
    );
    // Pulled out a little and let go near its place: back in line.
    canvas.press(black, false);
    assert!(canvas.start_drag(black));
    canvas.drag_to(130.0, 160.0);
    canvas.drop(false);
    let place = &canvas.places()[black];
    assert_eq!((place.x, place.y), (116.0, 148.0));
}
