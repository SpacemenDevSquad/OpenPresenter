use crate::controller::editor::dragging::{Edges, keep_aspect, turned_resize_origin};
use model::Frame;

const START: Frame = Frame {
    x: 100,
    y: 100,
    width: 400,
    height: 200,
    rotation: 0,
};

fn edges(bits: i32) -> Edges {
    Edges::from_bits(bits)
}

#[test]
fn upright_the_opposite_edge_stays() {
    // Right edge dragged 100 wider: the left stays.
    assert_eq!(turned_resize_origin(START, 500, 200, edges(2)), (100, 100));
    // Left edge: the right stays (at 500).
    assert_eq!(turned_resize_origin(START, 500, 200, edges(1)), (0, 100));
    // Top-left corner: the bottom-right stays.
    assert_eq!(turned_resize_origin(START, 500, 300, edges(1 | 4)), (0, 0));
}

#[test]
fn turned_the_opposite_side_stays_on_screen() {
    // A 400 x 200 box turned a quarter, centered at (300, 200): on
    // screen it is 200 wide and 400 tall, and its own right side faces
    // down. Dragging that side 100 further keeps its left side (now
    // facing up, at y 0) in place: the box grows downwards.
    let turned = Frame {
        rotation: 90,
        ..START
    };
    let (x, y) = turned_resize_origin(turned, 500, 200, edges(2));
    let center = (x as f64 + 250.0, y as f64 + 100.0);
    assert_eq!(center, (300.0, 250.0), "the center moves down half of 100");
    let bounds = Frame {
        x,
        y,
        width: 500,
        height: 200,
        rotation: 90,
    }
    .bounds();
    assert_eq!(bounds.y, 0, "its top on screen stays");
    assert_eq!(bounds.height, 500);
}

#[test]
fn corner_handles_keep_the_shape() {
    // Bottom-right, dragged mostly right: the height follows.
    assert_eq!(
        keep_aspect(START, START, (100, 100, 500, 210), edges(2 | 8)),
        (100, 100, 500, 250)
    );
    // Top-left, dragged mostly up: the width follows, and the bottom
    // right corner stays.
    assert_eq!(
        keep_aspect(START, START, (90, 50, 410, 250), edges(1 | 4)),
        (0, 50, 500, 250)
    );
}

#[test]
fn a_steady_mouse_gives_a_steady_size() {
    // The flicker the owner saw: after one step the frame is taller
    // than the mouse asked for, so the handle's next report has a
    // height that doesn't match the mouse. The size must not change.
    let first = keep_aspect(START, START, (100, 100, 600, 220), edges(2 | 8));
    assert_eq!(first, (100, 100, 600, 300));
    let current = Frame {
        x: first.0,
        y: first.1,
        width: first.2 as u32,
        height: first.3 as u32,
        rotation: 0,
    };
    // Same mouse position: the right edge still at 700 (width 600); the
    // bottom handle now 80 px below the mouse.
    let again = keep_aspect(START, current, (100, 100, 600, 220), edges(2 | 8));
    assert_eq!(again, first);
}

#[test]
fn side_handles_keep_the_shape() {
    // The right edge: taller with the width.
    assert_eq!(
        keep_aspect(START, START, (100, 100, 600, 200), edges(2)),
        (100, 100, 600, 300)
    );
    // The top edge: the bottom stays.
    assert_eq!(
        keep_aspect(START, START, (100, 0, 400, 300), edges(4)),
        (100, 0, 600, 300)
    );
}
