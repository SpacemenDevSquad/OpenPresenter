use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{CLEAR, REPEAT};
use crate::controller::macros::canvas::test_support::canvas;

#[test]
fn the_area_the_blocks_cover() {
    let mut canvas = canvas();
    canvas.start_new(CLEAR, 500.0, 500.0);
    canvas.drop(false);
    assert_eq!(canvas.bounds(), Some((100.0, 100.0, 700.0, 548.0)));
    assert_eq!(Canvas::default().bounds(), None);
}

#[test]
fn a_block_inside_another_is_drawn_over_it() {
    use model::{Block, BlockStack};
    let stacks = [BlockStack {
        x: 0,
        y: 0,
        blocks: vec![Block::Repeat {
            times: 2.into(),
            body: vec![
                Block::Clear,
                Block::Repeat {
                    times: 3.into(),
                    body: vec![Block::Clear],
                },
            ],
        }],
    }];
    let canvas = Canvas::from_stacks(&stacks, Vec::new());
    let places = canvas.places_named(&|_, _| String::new(), &|_| String::new());
    let mut depths: Vec<(i32, i32)> = places
        .iter()
        .map(|place| (place.kind, place.depth))
        .collect();
    depths.sort();
    assert_eq!(depths, [(CLEAR, 1), (CLEAR, 2), (REPEAT, 0), (REPEAT, 1)]);
}
