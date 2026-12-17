use crate::test_support::{HEIGHT, SIZE, WIDTH, ink, lit, pixel, rectangle, render_slide};
use model::{Element, Rectangle, StrokeStyle};

#[test]
fn rectangles_are_filled_with_their_color() {
    let image = render_slide(&rectangle(|_| {}));
    // The middle of the slide is inside the 40% x 30% rectangle.
    assert_eq!(
        pixel(&image, WIDTH / 2, HEIGHT / 2),
        [0x3B, 0x6B, 0xFF, 255]
    );
    assert_eq!(pixel(&image, 5, 5)[..3], [0, 0, 0]);
    // 40% x 30% of the image is lit.
    let area = lit(&image).count() as f32 / (WIDTH * HEIGHT) as f32;
    assert!((0.11..0.13).contains(&area), "{area}");
}

#[test]
fn a_see_through_fill_blends_and_no_fill_draws_nothing() {
    let half = render_slide(&rectangle(|rectangle| {
        rectangle.fill = model::Color::rgba(255, 255, 255, 128);
    }));
    let [red, ..] = pixel(&half, WIDTH / 2, HEIGHT / 2);
    assert!((120..=136).contains(&red), "{red}");
    let none = render_slide(&rectangle(|rectangle| {
        rectangle.fill = model::Color::rgba(255, 255, 255, 0);
    }));
    assert_eq!(lit(&none).count(), 0);
}

#[test]
fn outlines_are_drawn_inside_in_each_style() {
    let outline = |style| {
        render_slide(&rectangle(|rectangle| {
            rectangle.fill = model::Color::rgba(0, 0, 0, 0);
            rectangle.stroke_width = 16;
            rectangle.stroke_style = style;
        }))
    };
    let solid = outline(StrokeStyle::Solid);
    let dashed = outline(StrokeStyle::Dashed);
    let dotted = outline(StrokeStyle::Dotted);
    // The rectangle spans x 144..336 in the image; the outline stays
    // inside it, and the middle stays empty.
    assert!(lit(&solid).all(|(x, _)| (144..336).contains(&x)));
    assert_eq!(pixel(&solid, WIDTH / 2, HEIGHT / 2)[..3], [0, 0, 0]);
    assert!(ink(&solid) > ink(&dashed), "dashes leave gaps");
    assert!(ink(&dashed) > ink(&dotted), "dots are smaller");
    assert!(ink(&dotted) > 0, "dots are drawn");
}

#[test]
fn rounded_corners_cut_off_the_corner_pixels() {
    let square = render_slide(&rectangle(|_| {}));
    let rounded = render_slide(&rectangle(|rectangle| rectangle.corner_radius = 100));
    // The top-left corner of the rectangle in the image is (144, 94).
    assert_ne!(pixel(&square, 145, 95)[..3], [0, 0, 0]);
    assert_eq!(pixel(&rounded, 145, 95)[..3], [0, 0, 0]);
    assert!(ink(&rounded) < ink(&square));
}

#[test]
fn rectangles_are_drawn_in_order() {
    let mut slide = rectangle(|_| {});
    slide.elements.push(Element::Rectangle(Rectangle {
        fill: model::Color::rgb(255, 0, 0),
        ..Rectangle::new_on(SIZE)
    }));
    let image = render_slide(&slide);
    assert_eq!(pixel(&image, WIDTH / 2, HEIGHT / 2), [255, 0, 0, 255]);
}
