use crate::moving_layers::LayerDraw;
use crate::renderer::{RenderedSlide, SlideRenderer};
use crate::test_support::{HEIGHT, SIZE, WIDTH, pixel, video_slide};
use model::{Element, Slide};

fn is_video(element: &Element) -> bool {
    matches!(element, Element::Video(_))
}

fn still(draw: &LayerDraw) -> &RenderedSlide {
    match draw {
        LayerDraw::Still(image) => image,
        LayerDraw::Moving { .. } => panic!("a still image was expected"),
    }
}

#[test]
fn a_video_slide_splits_into_layers_around_the_video() {
    let layers = SlideRenderer::new()
        .render_moving(&video_slide(), SIZE, WIDTH, HEIGHT, is_video)
        .expect("draws")
        .expect("has a video");
    assert_eq!(layers.draws.len(), 3, "below, the video, above");
    // Below: the red rectangle everywhere, no placeholder.
    let below = still(&layers.draws[0]);
    assert_eq!(pixel(below, WIDTH / 4, HEIGHT / 2), [255, 0, 0, 255]);
    // Above: only the green square, the rest see-through.
    let above = still(&layers.draws[2]);
    assert_eq!(pixel(above, 2, 2), [0, 255, 0, 255]);
    assert_eq!(pixel(above, WIDTH / 4, HEIGHT / 2)[3], 0);
    let [(_, [left, top, width, height])] = layers.moving().collect::<Vec<_>>()[..] else {
        panic!("one moving element");
    };
    assert_eq!((left, top), (0.0, 0.0));
    assert!((width - WIDTH as f32 / 2.0).abs() < 1.0, "{width}");
    assert!((height - HEIGHT as f32).abs() < 1.0, "{height}");
    // No video: no layers.
    let plain = Slide::from_text("Hello", SIZE);
    assert!(
        SlideRenderer::new()
            .render_moving(&plain, SIZE, WIDTH, HEIGHT, is_video)
            .expect("draws")
            .is_none()
    );
}

#[test]
fn many_videos_need_only_the_images_between_them() {
    let media = model::MediaId::from_hex(&"cd".repeat(16)).expect("hex");
    let mut slide = video_slide();
    // Four more videos side by side, then the green square on top.
    let green = slide.elements.pop().expect("the green square");
    for _ in 0..4 {
        slide.elements.push(Element::Video(model::VideoBox::new_on(
            SIZE,
            media.clone(),
            16,
            9,
        )));
    }
    slide.elements.push(green);
    let layers = SlideRenderer::new()
        .render_moving(&slide, SIZE, WIDTH, HEIGHT, is_video)
        .expect("draws")
        .expect("has videos");
    assert_eq!(layers.moving().count(), 5);
    let stills = layers
        .draws
        .iter()
        .filter(|draw| matches!(draw, LayerDraw::Still(_)))
        .count();
    assert_eq!(
        stills, 2,
        "the background and the green square, nothing between"
    );
    assert!(matches!(layers.draws[0], LayerDraw::Still(_)));
    assert!(matches!(layers.draws.last(), Some(LayerDraw::Still(_))));
}
