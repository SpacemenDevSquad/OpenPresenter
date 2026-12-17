use crate::controller::show::slides::clipboard::{PASTE_OFFSET, offset_copy};
use model::{Element, SlideSize};

#[test]
fn pasted_elements_are_offset() {
    let element = Element::Rectangle(model::Rectangle::new_on(SlideSize::default()));
    let copy = offset_copy(&element);
    assert_eq!(copy.frame().x, element.frame().x + PASTE_OFFSET);
    assert_eq!(copy.frame().y, element.frame().y + PASTE_OFFSET);
}
