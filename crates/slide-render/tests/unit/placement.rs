use crate::placement::Placement;
use crate::renderer::SlideRenderer;
use crate::test_support::{HEIGHT, WIDTH, lit};
use model::{Element, Frame, Rectangle, Slide, SlideSize};

#[test]
fn a_narrower_slide_gets_black_bars() {
    let mut slide = Slide::from_text("Wide words across", SlideSize::STANDARD);
    slide.elements.push(Element::Rectangle(Rectangle {
        frame: Frame {
            x: -500,
            y: 0,
            width: 3000,
            height: 1080,
            rotation: 0,
        },
        ..Rectangle::new_on(SlideSize::STANDARD)
    }));
    let image = SlideRenderer::new()
        .render(&slide, SlideSize::STANDARD, WIDTH, HEIGHT)
        .expect("valid size");
    // A 4:3 slide 270 high is 360 wide: 60-pixel bars on each side.
    assert!(lit(&image).all(|(x, _)| (60..420).contains(&x)));
    assert!(lit(&image).count() > 0);
}

#[test]
fn placement_centres_the_slide() {
    let placement = Placement::fit(SlideSize::STANDARD, 1920, 1080);
    assert_eq!(placement.scale, 1.0);
    assert_eq!((placement.left, placement.top), (240.0, 0.0));
    let placement = Placement::fit(SlideSize::WIDESCREEN, 1440, 1080);
    assert_eq!(placement.scale, 0.75);
    assert_eq!((placement.left, placement.top), (0.0, 135.0));
}
