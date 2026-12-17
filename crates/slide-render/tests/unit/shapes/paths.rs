use crate::renderer::{RenderedSlide, SlideRenderer};
use crate::test_support::{HEIGHT, SIZE, WIDTH, pixel, rectangle, render_slide};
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

/// The gradient's color at places across a black-to-white rectangle.
fn gradient_at(angle: i32, places: &[(u32, u32)]) -> Vec<u8> {
    let image = render_slide(&rectangle(|rectangle| {
        rectangle.frame = model::Frame {
            x: 0,
            y: 0,
            width: SIZE.width,
            height: SIZE.height,
            rotation: 0,
        };
        rectangle.fill = model::Color::BLACK;
        rectangle.gradient = Some(model::Gradient {
            end: model::Color::WHITE,
            angle,
        });
    }));
    places
        .iter()
        .map(|&(x, y)| pixel(&image, x, y)[0])
        .collect()
}

#[test]
fn gradients_run_the_way_their_angle_says() {
    let corners = [
        (1, 1),
        (WIDTH - 2, 1),
        (1, HEIGHT - 2),
        (WIDTH - 2, HEIGHT - 2),
    ];
    let near = |value: u8, wanted: u8| value.abs_diff(wanted) < 6;
    // Left to right, top to bottom, and corner to corner.
    for (angle, wanted) in [
        (0, [0, 255, 0, 255]),
        (90, [0, 0, 255, 255]),
        (180, [255, 0, 255, 0]),
        (270, [255, 255, 0, 0]),
    ] {
        let found = gradient_at(angle, &corners);
        assert!(
            found
                .iter()
                .zip(wanted)
                .all(|(&value, wanted)| near(value, wanted)),
            "{angle}: {found:?}"
        );
    }
    let slanted = gradient_at(45, &corners);
    assert!(near(slanted[0], 0) && near(slanted[3], 255), "{slanted:?}");
    let middle = gradient_at(45, &[(WIDTH / 2, HEIGHT / 2)]);
    assert!(near(middle[0], 128), "{middle:?}");
}

#[test]
fn a_gradient_shows_when_only_its_second_color_does() {
    let image = render_slide(&rectangle(|rectangle| {
        rectangle.fill = model::Color::transparent();
        rectangle.gradient = Some(model::Gradient {
            end: model::Color::WHITE,
            angle: 90,
        });
    }));
    // Nothing at the top, white at the bottom, and white (not gray mixed
    // with black) fading in between.
    assert!(pixel(&image, WIDTH / 2, 96)[0] < 16);
    assert!(pixel(&image, WIDTH / 2, 173)[0] > 240);
    let middle = pixel(&image, WIDTH / 2, HEIGHT / 2)[0];
    assert!((118..=138).contains(&middle), "{middle}");
}
