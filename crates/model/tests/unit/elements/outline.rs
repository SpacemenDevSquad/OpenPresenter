use crate::color::Color;
use crate::elements::element::Element;
use crate::elements::shapes::{Outline, Rectangle, StrokeStyle};
use crate::frame::SlideSize;
use crate::slides::slide::Slide;
use crate::text::text_box::TextBox;

#[test]
fn every_element_has_an_outline() {
    let size = SlideSize::default();
    let mut text = Element::Text(TextBox::filling(size, "x"));
    assert_eq!(text.outline().fill, Color::transparent());
    let outline = Outline {
        fill: Color::rgb(1, 2, 3),
        gradient: None,
        stroke_width: 4,
        stroke_style: StrokeStyle::Dotted,
        stroke_color: Color::BLACK,
        corner_radius: 9,
    };
    text.set_outline(outline);
    assert_eq!(text.outline(), outline);
    let mut rectangle = Element::Rectangle(Rectangle::new_on(size));
    rectangle.set_outline(outline);
    assert_eq!(rectangle.outline(), outline);
}

#[test]
fn scaling_shrinks_outlines_and_corners_too() {
    let mut rectangle = Rectangle::new_on(SlideSize::WIDESCREEN);
    rectangle.stroke_width = 10;
    rectangle.corner_radius = 40;
    let slide = Slide {
        elements: vec![Element::Rectangle(rectangle)],
        ..Slide::default()
    };
    let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
    let Element::Rectangle(scaled) = &scaled.elements[0] else {
        panic!("still a rectangle");
    };
    assert_eq!((scaled.stroke_width, scaled.corner_radius), (8, 30));
    assert_eq!(scaled.frame.width, 576);
}
