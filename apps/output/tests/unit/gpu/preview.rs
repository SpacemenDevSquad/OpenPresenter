use crate::gpu::preview::picture_rect;

#[test]
fn a_wide_display_fills_the_width_and_sits_in_the_middle_below_the_row() {
    // 16:9 in a tall window: as wide as the margins allow.
    let [left, top, width, height] = picture_rect((400, 600), (1920, 1080), 20.0, 28.0);
    assert_eq!((left, width), (20.0, 360.0));
    assert!((height - 202.5).abs() < 0.01);
    // In the middle of the room between the row and the bottom margin.
    let room = 600.0 - 28.0 - 20.0;
    assert!((top - (28.0 + (room - 202.5) / 2.0)).abs() < 0.01);
}

#[test]
fn a_tall_display_fills_the_height_under_the_row() {
    let [left, top, width, height] = picture_rect((800, 448), (1080, 1920), 20.0, 28.0);
    assert_eq!((top, height), (28.0, 400.0));
    assert!((width - 225.0).abs() < 0.01);
    assert!((left - (800.0 - 225.0) / 2.0).abs() < 0.01);
}

#[test]
fn a_tiny_window_still_gets_a_picture() {
    let [_, _, width, height] = picture_rect((10, 10), (0, 0), 20.0, 28.0);
    assert!(width >= 1.0 && height >= 1.0);
}
