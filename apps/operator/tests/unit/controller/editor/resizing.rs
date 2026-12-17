use crate::controller::editor::resizing::{clamp_edge, resized};

#[test]
fn resizing_keeps_a_minimum_size() {
    // Plenty of room: taken as is.
    assert_eq!(clamp_edge(100, 200, 100, 300), (100, 300));
    assert_eq!(clamp_edge(100, 200, 50, 250), (50, 250));
    // Dragging the far edge too far: the start stays.
    assert_eq!(clamp_edge(100, 200, 100, 5), (100, 20));
    // Dragging the start edge too far: the far edge (300) stays.
    assert_eq!(clamp_edge(100, 200, 295, 5), (280, 20));
}

#[test]
fn sizes_keep_their_shape_when_locked() {
    let shape = (400, 300);
    // 400 x 300: a width of 800 makes it 600 tall, locked.
    assert_eq!(resized(shape, shape, 0, |_| 800, true), (800, 600));
    assert_eq!(resized(shape, shape, 0, |_| 800, false), (800, 300));
    // A height of 150 makes it 200 wide.
    assert_eq!(resized(shape, shape, 1, |_| 150, true), (200, 150));
    // The arrows step by one; the other side rounds.
    assert_eq!(
        resized(shape, shape, 0, |width| width + 1, true),
        (401, 301)
    );
    assert_eq!(
        resized(shape, shape, 1, |_| 0, true),
        (1, 1),
        "never smaller than 1"
    );
}

/// Regression: stepping a wide shape's width one pixel at a time never
/// changed its height, since each step rounded from the last.
#[test]
fn stepping_a_locked_width_keeps_the_first_proportions() {
    let shape = (768, 324);
    let mut size = shape;
    for _ in 0..100 {
        size = resized(size, shape, 0, |width| width + 1, true);
    }
    assert_eq!(size, (868, 366), "324 * 868 / 768 = 366.2");
}
