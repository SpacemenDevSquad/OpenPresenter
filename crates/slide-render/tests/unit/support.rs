//! What the tests beside it share.

use crate::renderer::{RenderedSlide, SlideRenderer};
use model::{Element, Rectangle, Slide, SlideSize, TextBox, TextSpan, TextStyle};

/// Small size keeps snapshot files tiny while still exercising layout.
pub(crate) const WIDTH: u32 = 480;

pub(crate) const HEIGHT: u32 = 270;

pub(crate) const SIZE: SlideSize = SlideSize::WIDESCREEN;

/// A slide with `text` in one box filling the slide, with Autosize on
/// (as the oldest snapshots show).
pub(crate) fn autosized(text: &str) -> Slide {
    styled(text, |style| style.autosize = true)
}

pub(crate) fn render(text: &str) -> RenderedSlide {
    render_slide(&autosized(text))
}

pub(crate) fn render_slide(slide: &Slide) -> RenderedSlide {
    SlideRenderer::new()
        .render(slide, SIZE, WIDTH, HEIGHT)
        .expect("valid size")
}

/// A slide with one text box filling the slide, in a changed style.
pub(crate) fn styled(text: &str, change: impl FnOnce(&mut TextStyle)) -> Slide {
    let mut text_box = TextBox::filling(SIZE, text);
    change(&mut text_box.style);
    Slide {
        elements: vec![Element::Text(text_box)],
        ..Slide::default()
    }
}

pub(crate) fn rectangle(change: impl FnOnce(&mut Rectangle)) -> Slide {
    let mut rectangle = Rectangle::new_on(SIZE);
    change(&mut rectangle);
    Slide {
        elements: vec![Element::Rectangle(rectangle)],
        ..Slide::default()
    }
}

pub(crate) fn pixel(image: &RenderedSlide, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * image.width + x) * 4) as usize;
    image.rgba[index..index + 4].try_into().expect("four bytes")
}

/// Pixels that aren't black.
pub(crate) fn lit(image: &RenderedSlide) -> impl Iterator<Item = (u32, u32)> + '_ {
    (0..image.height).flat_map(move |y| {
        (0..image.width)
            .filter(move |&x| pixel(image, x, y)[..3] != [0, 0, 0])
            .map(move |x| (x, y))
    })
}

/// Sum of brightness over the image: more ink, bigger number.
pub(crate) fn ink(image: &RenderedSlide) -> u64 {
    image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| u64::from(pixel[0]) + u64::from(pixel[1]) + u64::from(pixel[2]))
        .sum()
}

/// A title with a smaller, red author line under it (ADR-0005).
pub(crate) fn title_and_author(change: impl FnOnce(&mut TextBox)) -> Slide {
    let mut text_box = TextBox::filling(SIZE, "Amazing Grace\nJohn Newton");
    text_box.style.font_size = 120;
    text_box.spans = vec![TextSpan {
        start: 14,
        end: 25,
        font_size: Some(40),
        color: Some(model::Color::rgb(0xFF, 0, 0)),
        ..Default::default()
    }];
    change(&mut text_box);
    Slide {
        elements: vec![Element::Text(text_box)],
        ..Slide::default()
    }
}

pub(crate) fn red_pixels(image: &RenderedSlide) -> usize {
    lit(image)
        .filter(|&(x, y)| {
            let [red, green, blue, _] = pixel(image, x, y);
            red > 128 && green < 64 && blue < 64
        })
        .count()
}

/// A stored WebP picture of `width` x `height` pixels in one color.
pub(crate) fn webp_picture(width: u32, height: u32, color: [u8; 4]) -> model::StoredImage {
    let picture = image::RgbaImage::from_pixel(width, height, image::Rgba(color));
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .encode(&picture, width, height, image::ExtendedColorType::Rgba8)
        .expect("encodes");
    model::StoredImage {
        id: model::ImageId::of(&bytes),
        kind: model::ImageKind::WebP,
        width,
        height,
        bytes,
    }
}

/// A slide: a red rectangle, a video on the left half, then a green
/// square on top of the video.
pub(crate) fn video_slide() -> Slide {
    let media = model::MediaId::from_hex(&"ab".repeat(16)).expect("hex");
    let mut video = model::VideoBox::new_on(SIZE, media, 16, 9);
    video.frame = model::Frame {
        x: 0,
        y: 0,
        width: SIZE.width / 2,
        height: SIZE.height,
        rotation: 0,
    };
    let mut red = Rectangle::new_on(SIZE);
    red.frame = model::Frame {
        x: 0,
        y: 0,
        width: SIZE.width,
        height: SIZE.height,
        rotation: 0,
    };
    red.fill = model::Color::rgb(255, 0, 0);
    let mut green = Rectangle::new_on(SIZE);
    green.frame = model::Frame {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
        rotation: 0,
    };
    green.fill = model::Color::rgb(0, 255, 0);
    Slide {
        elements: vec![
            Element::Rectangle(red),
            Element::Video(video),
            Element::Rectangle(green),
        ],
        ..Slide::default()
    }
}

pub(crate) fn encode_png(image: &RenderedSlide) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(&image.rgba).expect("png data");
    writer.finish().expect("png finish");
    bytes
}
