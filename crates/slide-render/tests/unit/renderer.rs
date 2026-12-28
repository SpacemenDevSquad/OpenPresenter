use crate::renderer::{RenderError, SlideRenderer};
use crate::test_support::{
    HEIGHT, SIZE, WIDTH, autosized, encode_png, ink, lit, pixel, rectangle, render, render_slide,
    styled, title_and_author,
};
use model::{Element, Frame, Rectangle, Slide, SlideSize, StrokeStyle, TextAlignment, TextBox};

#[test]
fn hidden_elements_are_drawn_nowhere() {
    let mut slide = rectangle(|rectangle| rectangle.fill = model::Color::WHITE);
    assert!(ink(&render_slide(&slide)) > 0);
    slide.elements[0].set_hidden(true);
    assert_eq!(ink(&render_slide(&slide)), 0, "a hidden element");
    // A hidden video isn't played: nothing on the slide moves.
    let video = model::VideoBox::new_on(
        SIZE,
        model::MediaId::from_hex(&"0f".repeat(16)).expect("hex"),
        1920,
        1080,
    );
    let mut slide = Slide {
        elements: vec![Element::Video(video)],
        ..Slide::default()
    };
    let moving = |element: &Element| matches!(element, Element::Video(_));
    let mut renderer = SlideRenderer::new();
    assert!(
        renderer
            .render_moving(&slide, SIZE, WIDTH, HEIGHT, moving)
            .expect("drawn")
            .is_some()
    );
    slide.elements[0].set_hidden(true);
    assert!(
        renderer
            .render_moving(&slide, SIZE, WIDTH, HEIGHT, moving)
            .expect("drawn")
            .is_none()
    );
}

#[test]
fn a_turned_element_is_drawn_turned() {
    // A wide bar in the middle of the slide, turned a quarter: it
    // stands upright.
    let slide = rectangle(|rectangle| {
        rectangle.frame = Frame {
            x: 760,
            y: 490,
            width: 400,
            height: 100,
            rotation: 90,
        };
    });
    let image = render_slide(&slide);
    let (sx, sy) = (WIDTH as f32 / 1920.0, HEIGHT as f32 / 1080.0);
    let at = |x: f32, y: f32| pixel(&image, (x * sx) as u32, (y * sy) as u32);
    let black = [0, 0, 0, 255];
    assert_ne!(at(960.0, 540.0), black, "the center");
    assert_ne!(at(960.0, 380.0), black, "above: it reaches up now");
    assert_ne!(at(960.0, 700.0), black, "below");
    assert_eq!(at(800.0, 540.0), black, "beside: not across any more");
    assert_eq!(at(1120.0, 540.0), black);
    // The upright box around it, for snapping.
    assert_eq!(
        slide.elements[0].frame().bounds(),
        Frame {
            x: 910,
            y: 340,
            width: 100,
            height: 400,
            rotation: 0,
        }
    );
}

#[test]
fn output_has_requested_size_and_is_opaque() {
    let image = render("Hello");
    assert_eq!((image.width, image.height), (WIDTH, HEIGHT));
    assert_eq!(image.rgba.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(
        image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 255)
    );
}

#[test]
fn zero_size_is_an_error() {
    let result = SlideRenderer::new().render(&autosized("Hi"), SIZE, 0, 100);
    assert_eq!(
        result,
        Err(RenderError::InvalidSize {
            width: 0,
            height: 100
        })
    );
}

#[test]
fn empty_slide_is_all_black() {
    for image in [render(""), render_slide(&Slide::default())] {
        assert_eq!(lit(&image).count(), 0);
    }
}

#[test]
fn snapshot_fixed_size_verse() {
    insta::assert_binary_snapshot!(
        ".png",
        encode_png(&render_slide(&styled(
            "Amazing grace, how sweet the sound\nThat saved a wretch like me\n\
                 I once was lost, but now am found\nWas blind, but now I see",
            |style| style.font_size = 80,
        )))
    );
}

#[test]
fn snapshot_autosize_single_line() {
    insta::assert_binary_snapshot!(".png", encode_png(&render("Amazing Grace")));
}

#[test]
fn snapshot_title_with_a_styled_author_line() {
    insta::assert_binary_snapshot!(".png", encode_png(&render_slide(&title_and_author(|_| {}))));
}

#[test]
fn an_element_can_be_drawn_alone_on_transparent() {
    let mut rectangle = Rectangle::new_on(SIZE);
    rectangle.fill = model::Color::rgb(255, 0, 0);
    let image = SlideRenderer::new()
        .render_element(&Element::Rectangle(rectangle), 40, 20)
        .expect("draws");
    assert_eq!((image.width, image.height), (40, 20));
    assert_eq!(
        pixel(&image, 20, 10),
        [255, 0, 0, 255],
        "it fills the image"
    );
    let mut outlined = Rectangle::new_on(SIZE);
    outlined.fill = model::Color::transparent();
    outlined.stroke_width = 100;
    let image = SlideRenderer::new()
        .render_element(&Element::Rectangle(outlined), 400, 300)
        .expect("draws");
    assert_eq!(
        pixel(&image, 200, 150)[3],
        0,
        "transparent inside, not black"
    );
}

#[test]
fn snapshot_autosize_verse() {
    insta::assert_binary_snapshot!(
        ".png",
        encode_png(&render(
            "Amazing grace, how sweet the sound\nThat saved a wretch like me\n\
                 I once was lost, but now am found\nWas blind, but now I see"
        ))
    );
}

#[test]
fn snapshot_autosize_long_line_wraps() {
    insta::assert_binary_snapshot!(
        ".png",
        encode_png(&render(
            "This single line is far too long to fit across the slide at the \
                 largest size, so it has to wrap onto several lines and shrink"
        ))
    );
}

#[test]
fn snapshot_elements_on_a_4_3_slide() {
    let size = SlideSize::STANDARD;
    let mut slide = Slide::default();
    slide.elements.push(Element::Rectangle(Rectangle {
        tag: model::Tag::new(),
        frame: Frame {
            x: 40,
            y: 40,
            width: 1360,
            height: 1000,
            rotation: 0,
        },
        fill: model::Color::rgba(0x3B, 0x6B, 0xFF, 0x40),
        gradient: None,
        stroke_width: 12,
        stroke_style: StrokeStyle::Dashed,
        stroke_color: model::Color::rgb(0x8B, 0x5C, 0xF6),
        corner_radius: 60,
        class: String::new(),
        hidden: false,
    }));
    let mut title = TextBox {
        frame: Frame {
            x: 120,
            y: 100,
            width: 1200,
            height: 260,
            rotation: 0,
        },
        ..TextBox::filling(size, "Montserrat Black")
    };
    title.style.font_family = "Montserrat".into();
    title.style.weight = 900;
    title.style.autosize = true;
    title.style.alignment = TextAlignment::Left;
    slide.elements.push(Element::Text(title));
    let mut body = TextBox {
        frame: Frame {
            x: 120,
            y: 420,
            width: 1200,
            height: 560,
            rotation: 0,
        },
        ..TextBox::filling(
            size,
            "Lora italic, underlined and struck through, justified across the box",
        )
    };
    body.style.font_family = "Lora".into();
    body.style.italic = true;
    body.style.underline = true;
    body.style.strikethrough = true;
    body.style.font_size = 80;
    body.style.alignment = TextAlignment::Justify;
    slide.elements.push(Element::Text(body));
    slide.elements.push(Element::Rectangle(Rectangle {
        tag: model::Tag::new(),
        frame: Frame {
            x: 1240,
            y: 960,
            width: 120,
            height: 60,
            rotation: 0,
        },
        fill: model::Color::rgba(0, 0, 0, 0),
        gradient: None,
        stroke_width: 8,
        stroke_style: StrokeStyle::Dotted,
        stroke_color: model::Color::WHITE,
        corner_radius: 30,
        class: String::new(),
        hidden: false,
    }));
    let image = SlideRenderer::new()
        .render(&slide, size, WIDTH, HEIGHT)
        .expect("drawn");
    insta::assert_binary_snapshot!(".png", encode_png(&image));
}

#[test]
fn a_renderer_without_fonts_draws_text_once_given_one() {
    let slide = styled("Words", |_| {});
    let mut renderer = SlideRenderer::without_fonts();
    let blank = renderer
        .render(&slide, SIZE, WIDTH, HEIGHT)
        .expect("valid size");
    assert_eq!(ink(&blank), 0, "no fonts, no letters");
    let noto = crate::bundled_font_files()
        .into_iter()
        .find(|file| file.ends_with("NotoSans.ttf"))
        .expect("the bundled Noto Sans");
    renderer.add_font(std::fs::read(noto).expect("readable"));
    let drawn = renderer
        .render(&slide, SIZE, WIDTH, HEIGHT)
        .expect("valid size");
    assert_eq!(
        drawn,
        render_slide(&slide),
        "the same as with the bundled fonts"
    );
}
