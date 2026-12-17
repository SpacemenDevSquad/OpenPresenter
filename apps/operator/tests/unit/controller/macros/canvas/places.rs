use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::CLEAR;
use crate::controller::macros::canvas::test_support::canvas;

#[test]
fn the_area_the_blocks_cover() {
    let mut canvas = canvas();
    canvas.start_new(CLEAR, 500.0, 500.0);
    canvas.drop(false);
    assert_eq!(canvas.bounds(), Some((100.0, 100.0, 700.0, 548.0)));
    assert_eq!(Canvas::default().bounds(), None);
}
