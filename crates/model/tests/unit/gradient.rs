use crate::{Color, Element, Ellipse, Gradient, Rectangle, Shape, ShapeKind, SlideSize, TextBox};

#[test]
fn the_second_color_stands_out_from_the_first() {
    assert_eq!(Gradient::from_color(Color::WHITE).end, Color::BLACK);
    assert_eq!(
        Gradient::from_color(Color::rgb(0x3B, 0x6B, 0xFF)).end,
        Color::BLACK
    );
    assert_eq!(Gradient::from_color(Color::BLACK).end, Color::WHITE);
    assert_eq!(Gradient::from_color(Color::transparent()).end, Color::WHITE);
    assert_eq!(Gradient::from_color(Color::WHITE).angle, Gradient::DOWN);
}

#[test]
fn shapes_and_text_boxes_keep_a_gradient_and_others_have_none() {
    let size = SlideSize::default();
    let gradient = Some(Gradient::from_color(Color::WHITE));
    for mut element in [
        Element::Rectangle(Rectangle::new_on(size)),
        Element::Ellipse(Ellipse::new_on(size)),
        Element::Shape(Shape::new_on(size, ShapeKind::Star)),
        Element::Text(TextBox::filling(size, "Words")),
    ] {
        assert!(element.can_have_gradient());
        assert_eq!(element.outline().gradient, None);
        let mut outline = element.outline();
        outline.gradient = gradient;
        element.set_outline(outline);
        assert_eq!(element.outline().gradient, gradient);
    }
    let mut picture = Element::Image(crate::ImageBox::new_on(
        size,
        crate::ImageId::of(b"picture"),
        16,
        9,
    ));
    assert!(!picture.can_have_gradient());
    let mut outline = picture.outline();
    outline.gradient = gradient;
    picture.set_outline(outline);
    assert_eq!(picture.outline().gradient, None);
}
