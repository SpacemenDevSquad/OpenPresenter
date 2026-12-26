use crate::renderer::{RenderedSlide, SlideRenderer};
use crate::test_support::{HEIGHT, SIZE, WIDTH, lit, pixel, webp_picture};
use model::{Element, Slide, SlideSize};

/// Measures drawing a slide that a 4K photo fills, at 1920 × 1080: the
/// first time (the picture is decoded) and again (decoded already).
/// Slides are drawn ahead of time on a background thread, so this is
/// how far ahead a slide with a large picture must be prepared; the
/// crossfade itself only blends finished images. Run by hand, in a
/// release build, before tagging a phase:
/// `cargo test --release -p slide-render picture_slide_draw_time -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand before tagging"]
fn picture_slide_draw_time() {
    let (width, height) = (3840, 2160);
    // Photo-like: smooth colors with noise, so it doesn't compress away.
    let photo = image::RgbaImage::from_fn(width, height, |x, y| {
        let noise = ((x * 7919 + y * 104_729) % 23) as u8;
        image::Rgba([
            (x % 256) as u8 ^ noise,
            (y % 256) as u8,
            ((x + y) % 256) as u8,
            255,
        ])
    });
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .encode(&photo, width, height, image::ExtendedColorType::Rgba8)
        .expect("encodes");
    let picture = model::StoredImage {
        id: model::ImageId::of(&bytes),
        kind: model::ImageKind::WebP,
        width,
        height,
        bytes,
    };
    let slide = Slide {
        elements: vec![Element::Image(model::ImageBox::filling(
            SlideSize::WIDESCREEN,
            picture.id.clone(),
        ))],
        ..Slide::default()
    };
    let mut renderer = SlideRenderer::new();
    let pictures = [picture];
    renderer.set_image_source(Box::new(move |id: &model::ImageId| {
        pictures.iter().find(|picture| picture.id == *id).cloned()
    }));
    let timed = |renderer: &mut SlideRenderer| {
        let started = std::time::Instant::now();
        renderer
            .render(&slide, SlideSize::WIDESCREEN, 1920, 1080)
            .expect("draws");
        started.elapsed()
    };
    let first = timed(&mut renderer);
    let again = timed(&mut renderer);
    eprintln!("4K photo slide at 1920x1080: first {first:?} (decoding), again {again:?}");
}

fn svg_picture() -> model::StoredImage {
    let bytes = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#0000ff"/></svg>"##.to_vec();
    model::StoredImage {
        id: model::ImageId::of(&bytes),
        kind: model::ImageKind::Svg,
        width: 10,
        height: 10,
        bytes,
    }
}

/// Draws `slide` with `pictures` available.
fn render_with(slide: &Slide, pictures: Vec<model::StoredImage>) -> RenderedSlide {
    let mut renderer = SlideRenderer::new();
    renderer.set_image_source(Box::new(move |id: &model::ImageId| {
        pictures.iter().find(|picture| picture.id == *id).cloned()
    }));
    renderer
        .render(slide, SIZE, WIDTH, HEIGHT)
        .expect("valid size")
}

/// A slide with one picture filling its left half.
fn left_half(picture: &model::StoredImage, change: impl FnOnce(&mut model::ImageBox)) -> Slide {
    let mut image = model::ImageBox::new_on(SIZE, picture.id.clone(), 10, 10);
    image.frame = model::Frame {
        x: 0,
        y: 0,
        width: SIZE.width / 2,
        height: SIZE.height,
        rotation: 0,
    };
    change(&mut image);
    Slide {
        elements: vec![Element::Image(image)],
        ..Slide::default()
    }
}

#[test]
fn pictures_fill_their_frame() {
    let red = webp_picture(4, 4, [255, 0, 0, 255]);
    let image = render_with(&left_half(&red, |_| {}), vec![red]);
    assert_eq!(pixel(&image, 10, 135), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 230, 10), [255, 0, 0, 255]);
    assert_eq!(
        pixel(&image, 300, 135),
        [0, 0, 0, 255],
        "the right half is empty"
    );
}

#[test]
fn drawings_are_drawn_at_their_size() {
    let blue = svg_picture();
    let image = render_with(&left_half(&blue, |_| {}), vec![blue]);
    assert_eq!(pixel(&image, 120, 135), [0, 0, 255, 255]);
}

#[test]
fn a_missing_picture_draws_nothing() {
    let red = webp_picture(4, 4, [255, 0, 0, 255]);
    let image = render_with(&left_half(&red, |_| {}), Vec::new());
    assert_eq!(lit(&image).count(), 0);
}

#[test]
fn rounded_corners_cut_the_picture_and_outlines_go_on_top() {
    let red = webp_picture(4, 4, [255, 0, 0, 255]);
    let slide = left_half(&red, |image| {
        image.corner_radius = 200;
        image.stroke_width = 40;
        image.stroke_color = model::Color::rgb(0, 255, 0);
    });
    let image = render_with(&slide, vec![red]);
    assert_eq!(pixel(&image, 0, 0), [0, 0, 0, 255], "the corner is cut");
    assert_eq!(
        pixel(&image, 2, 135),
        [0, 255, 0, 255],
        "the outline is on top"
    );
    assert_eq!(pixel(&image, 120, 135), [255, 0, 0, 255]);
}

#[test]
fn a_cropped_picture_shows_only_the_part_left() {
    // Red on the left half, blue on the right.
    let mut picture = image::RgbaImage::new(8, 4);
    for (x, _, pixel) in picture.enumerate_pixels_mut() {
        *pixel = if x < 4 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 0, 255, 255])
        };
    }
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .encode(&picture, 8, 4, image::ExtendedColorType::Rgba8)
        .expect("encodes");
    let stored = model::StoredImage {
        id: model::ImageId::of(&bytes),
        kind: model::ImageKind::WebP,
        width: 8,
        height: 4,
        bytes,
    };
    // Its left half cut off (ADR-0006): only blue, all over its box.
    let slide = left_half(&stored, |image| {
        image.crop = model::Crop {
            left: 5000,
            ..model::Crop::NONE
        };
    });
    let image = render_with(&slide, vec![stored]);
    assert_eq!(pixel(&image, 70, 135), [0, 0, 255, 255]);
    assert_eq!(pixel(&image, 150, 135), [0, 0, 255, 255]);
}

#[test]
fn large_pictures_are_shrunk_smoothly() {
    // A fine checkerboard drawn far smaller than it is averages to gray
    // instead of shimmering.
    let mut picture = image::RgbaImage::new(1200, 1200);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        *pixel = if (x + y) % 2 == 0 {
            image::Rgba([255, 255, 255, 255])
        } else {
            image::Rgba([0, 0, 0, 255])
        };
    }
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .encode(&picture, 1200, 1200, image::ExtendedColorType::Rgba8)
        .expect("encodes");
    let stored = model::StoredImage {
        id: model::ImageId::of(&bytes),
        kind: model::ImageKind::WebP,
        width: 1200,
        height: 1200,
        bytes,
    };
    let image = render_with(&left_half(&stored, |_| {}), vec![stored]);
    let [red, ..] = pixel(&image, 120, 135);
    assert!((90..=165).contains(&red), "gray, not black or white: {red}");
}

#[test]
fn a_picture_that_arrives_later_is_drawn_once_missing_ones_are_forgotten() {
    let picture = webp_picture(8, 8, [255, 255, 255, 255]);
    let slide = Slide {
        elements: vec![Element::Image(model::ImageBox::filling(
            SIZE,
            picture.id.clone(),
        ))],
        ..Slide::default()
    };
    let arrived = std::sync::Arc::new(std::sync::Mutex::new(None));
    let source = arrived.clone();
    let mut renderer = SlideRenderer::new();
    renderer.set_image_source(Box::new(move |_: &model::ImageId| {
        source.lock().expect("not poisoned").clone()
    }));
    let draw = |renderer: &mut SlideRenderer| {
        let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
        lit(&image).count()
    };
    assert_eq!(draw(&mut renderer), 0, "not there yet");
    *arrived.lock().expect("not poisoned") = Some(picture);
    assert_eq!(draw(&mut renderer), 0, "missing is remembered");
    renderer.forget_missing_pictures();
    assert!(draw(&mut renderer) > 0);
}

/// `width` x `height` straight RGBA pixels all of `color`.
fn solid(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    color.repeat((width * height) as usize)
}

#[test]
fn a_picture_given_decoded_is_drawn_until_let_go() {
    let red = webp_picture(4, 4, [255, 0, 0, 255]);
    let slide = left_half(&red, |_| {});
    let mut renderer = SlideRenderer::new();
    assert!(renderer.give_picture(red.id.clone(), 2, 2, solid(2, 2, [0, 0, 255, 255])));
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    assert_eq!(pixel(&image, 10, 135), [0, 0, 255, 255], "no source needed");
    renderer.keep_given_pictures(std::slice::from_ref(&red.id), &[]);
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    assert_eq!(pixel(&image, 10, 135), [0, 0, 255, 255], "kept");
    renderer.keep_given_pictures(&[], &[]);
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    assert_eq!(lit(&image).count(), 0, "let go, and the source has none");
}

#[test]
fn a_picture_given_decoded_is_drawn_instead_of_the_sources() {
    let red = webp_picture(4, 4, [255, 0, 0, 255]);
    let slide = left_half(&red, |_| {});
    let mut renderer = SlideRenderer::new();
    let pictures = [red.clone()];
    renderer.set_image_source(Box::new(move |id: &model::ImageId| {
        pictures.iter().find(|picture| picture.id == *id).cloned()
    }));
    renderer.give_picture(red.id.clone(), 2, 2, solid(2, 2, [0, 255, 0, 255]));
    let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
    assert_eq!(pixel(&image, 10, 135), [0, 255, 0, 255]);
}

#[test]
fn pixels_that_do_not_make_the_size_are_refused() {
    let mut renderer = SlideRenderer::new();
    let id = model::ImageId::of(b"picture");
    assert!(!renderer.give_picture(id.clone(), 4, 4, solid(2, 2, [255, 255, 255, 255])));
    assert!(!renderer.give_picture(id, 0, 4, Vec::new()));
}
