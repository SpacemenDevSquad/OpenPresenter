use crate::renderer::{RenderedSlide, SlideRenderer};
use crate::test_support::{SIZE, pixel};
use model::Element;

/// A triangle, star or heart filling a 100 x 100 image.
fn drawn_shape(kind: model::ShapeKind) -> RenderedSlide {
    let mut shape = model::Shape::new_on(SIZE, kind);
    shape.fill = model::Color::WHITE;
    SlideRenderer::new()
        .render_element(&Element::Shape(shape), 100, 100)
        .expect("valid size")
}

#[test]
fn triangles_stars_and_hearts_fill_their_shape() {
    let lit = |image: &RenderedSlide, x: u32, y: u32| pixel(image, x, y)[3] > 128;
    let triangle = drawn_shape(model::ShapeKind::Triangle);
    assert!(lit(&triangle, 50, 50), "the middle");
    assert!(lit(&triangle, 50, 95), "the base");
    assert!(!lit(&triangle, 10, 10), "beside its top point");
    assert!(!lit(&triangle, 90, 10));
    let star = drawn_shape(model::ShapeKind::Star);
    assert!(lit(&star, 50, 50), "the middle");
    assert!(lit(&star, 50, 3), "its top point");
    assert!(!lit(&star, 25, 15), "between two points");
    assert!(!lit(&star, 50, 95), "between its two lower points");
    let heart = drawn_shape(model::ShapeKind::Heart);
    assert!(lit(&heart, 50, 50), "the middle");
    assert!(lit(&heart, 25, 15), "a lobe");
    assert!(!lit(&heart, 50, 5), "the dip between the lobes");
    assert!(!lit(&heart, 5, 95), "beside its bottom point");
}

#[test]
fn circles_fill_an_ellipse_inside_their_frame() {
    let mut circle = model::Ellipse::new_on(SIZE);
    circle.fill = model::Color::rgb(255, 0, 0);
    let image = SlideRenderer::new()
        .render_element(&Element::Ellipse(circle.clone()), 100, 100)
        .expect("draws");
    assert_eq!(
        pixel(&image, 50, 50),
        [255, 0, 0, 255],
        "filled in the middle"
    );
    assert_eq!(
        pixel(&image, 50, 2),
        [255, 0, 0, 255],
        "touches the top edge"
    );
    assert_eq!(pixel(&image, 3, 3)[3], 0, "the corners stay empty");
    // An outline only: a ring.
    circle.fill = model::Color::transparent();
    circle.stroke_width = 10;
    circle.stroke_color = model::Color::WHITE;
    let image = SlideRenderer::new()
        .render_element(&Element::Ellipse(circle), 100, 100)
        .expect("draws");
    assert_eq!(pixel(&image, 50, 50)[3], 0, "empty inside");
    assert_eq!(pixel(&image, 3, 3)[3], 0, "empty outside");
    assert_eq!(pixel(&image, 50, 1)[3], 255, "the ring at the edge");
}
