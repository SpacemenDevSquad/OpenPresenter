use crate::controller::editor::selection::elements_touching;
use model::{Element, Slide, SlideSize, TextBox};

#[test]
fn a_dragged_box_selects_what_it_touches() {
    let size = SlideSize::default();
    let mut left = TextBox::filling(size, "a");
    left.frame = model::Frame {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
        rotation: 0,
    };
    let mut right = left.clone();
    right.frame.x = 500;
    let slide = Slide {
        elements: vec![Element::Text(left), Element::Text(right)],
        ..Slide::default()
    };
    assert_eq!(elements_touching(&slide, (50, 50, 60, 60)), [0]);
    assert_eq!(elements_touching(&slide, (90, 0, 510, 10)), [0, 1]);
    assert!(elements_touching(&slide, (200, 200, 300, 300)).is_empty());
}
