use super::font_families_used;
use crate::{Element, Slide, SlideSize, TextSpan};

#[test]
fn boxes_and_their_styled_parts_name_families_once() {
    let mut slide = Slide::from_text("Amazing grace", SlideSize::default());
    let mut second = Slide::from_text("How sweet", SlideSize::default());
    if let Some(Element::Text(text)) = slide.elements.first_mut() {
        text.style.font_family = "Avenir Next".into();
        text.spans.push(TextSpan {
            start: 0,
            end: 7,
            font_family: Some("Georgia".into()),
            ..TextSpan::default()
        });
    }
    if let Some(Element::Text(text)) = second.elements.first_mut() {
        text.style.font_family = "avenir next".into();
    }
    assert_eq!(
        font_families_used([&slide, &second]),
        ["Avenir Next", "Georgia"]
    );
}
