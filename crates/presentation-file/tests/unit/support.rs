//! What the tests beside it share.

use crate::plain_text::item_from_text;
use model::{
    Color, Element, Frame, ImageId, Item, Library, Presentation, Rectangle, Slide, SlideSize,
    StoredImage, StrokeStyle, TextAlignment, TextBox,
};

pub(crate) const AMAZING_GRACE: &str = include_str!("../../../../docs/samples/amazing-grace.txt");

/// A slide using every element and setting.
fn styled_slide(size: SlideSize) -> Slide {
    let mut slide = Slide::default();
    let mut picture = model::ImageBox::new_on(size, sample_image().id, 580, 580);
    picture.corner_radius = 16;
    // Turned (ADR-0005).
    picture.frame.rotation = 30;
    slide.elements.push(Element::Image(picture));
    let mut video = model::VideoBox::new_on(
        size,
        model::MediaId::from_hex(&"0f".repeat(16)).expect("hex"),
        1920,
        1080,
    );
    video.looping = true;
    video.brightness = 70;
    video.volume = 80;
    video.start_ms = 1_500;
    video.end_ms = Some(9_250);
    video.skips = vec![model::VideoSkip {
        start_ms: 3_000,
        end_ms: 4_500,
    }];
    video.class = "background".into();
    slide.elements.push(Element::Video(video));
    // A star (ADR-0005), hidden (ADR-0005).
    let mut star = model::Shape::new_on(size, model::ShapeKind::Star);
    star.hidden = true;
    slide.elements.push(Element::Shape(star));
    // A curved line with an arrowhead (ADR-0005).
    let mut line = model::Line::new_on(size);
    line.add_point(model::LinePoint { x: 700, y: 500 });
    line.end_arrow = true;
    line.class = "pointer".into();
    slide.elements.push(Element::Line(line));
    // A camera and a sound input (ADR-0013).
    let mut live = model::LiveInputBox::new_on(size);
    live.kind = model::LiveKind::Video;
    live.source = Some(model::InputDevice {
        id: "camera-1".into(),
        name: "Capture Card".into(),
    });
    live.brightness = 60;
    // Cropped (ADR-0006).
    live.crop = model::Crop {
        left: 1000,
        top: 250,
        right: 0,
        bottom: 1250,
    };
    slide.elements.push(Element::LiveInput(live.clone()));
    live.kind = model::LiveKind::Audio;
    live.source = Some(model::InputDevice {
        id: "sound-1".into(),
        name: "Capture Card Audio".into(),
    });
    live.volume = 40;
    slide.elements.push(Element::LiveInput(live));
    // A sound on the slide (ADR-0012).
    let mut sound = model::AudioBox::new_on(
        size,
        model::MediaId::from_hex(&"a0".repeat(16)).expect("hex"),
    );
    sound.looping = true;
    sound.volume = 30;
    slide.elements.push(Element::Audio(sound));
    slide.elements.push(Element::Ellipse(model::Ellipse {
        stroke_width: 4,
        stroke_style: StrokeStyle::Dotted,
        ..model::Ellipse::new_on(size)
    }));
    slide.elements.push(Element::Rectangle(Rectangle {
        tag: model::Tag::new(),
        frame: Frame {
            x: 0,
            y: 860,
            width: 700,
            height: 180,
            rotation: 0,
        },
        fill: Color::rgba(0x3B, 0x6B, 0xFF, 0x80),
        gradient: Some(model::Gradient {
            end: Color::rgba(0x8B, 0x5C, 0xF6, 0x40),
            angle: 45,
        }),
        stroke_width: 6,
        stroke_style: StrokeStyle::Dashed,
        stroke_color: Color::WHITE,
        corner_radius: 24,
        class: "banner".into(),
        hidden: false,
    }));
    slide.elements.push(Element::Text(TextBox::filling(
        size,
        "Welcome!\nPlease find a seat",
    )));
    slide.elements.push(Element::Text(TextBox {
        tag: model::Tag::new(),
        frame: Frame {
            x: -10,
            y: 900,
            width: 600,
            height: 120,
            rotation: 0,
        },
        text: "Church name\nest. 1890".into(),
        style: model::TextStyle {
            font_family: "Montserrat".into(),
            font_size: 48,
            autosize: true,
            autosize_min: Some(20),
            autosize_max: Some(60),
            weight: 800,
            italic: true,
            underline: true,
            strikethrough: true,
            raise: model::TextRaise::Raised,
            color: Color::rgb(0x8B, 0x5C, 0xF6),
            alignment: TextAlignment::Justify,
            all_caps: true,
            vertical_alignment: model::VerticalAlignment::Bottom,
            line_spacing: 130,
            letter_outline: model::LetterOutline {
                width: 2,
                color: Color::BLACK,
            },
            shadow: model::TextShadow {
                on: true,
                gradient: Some(model::Gradient {
                    end: Color::WHITE,
                    angle: 0,
                }),
                ..Default::default()
            },
        },
        fill: Color::rgba(0, 0, 0, 0x80),
        gradient: None,
        stroke_width: 3,
        stroke_style: StrokeStyle::Dotted,
        stroke_color: Color::WHITE,
        corner_radius: 12,
        spans: vec![model::TextSpan {
            start: 12,
            end: 21,
            font_size: Some(24),
            italic: Some(false),
            color: Some(Color::WHITE),
            ..Default::default()
        }],
        import_lines: Some(4),
        text_source: Some(model::TextSource::NextSlide),
        class: "lyrics".into(),
        hidden: false,
    }));
    slide.label = Some(model::SlideLabel {
        name: "Welcome".into(),
        color: Color::rgb(0x2E, 0xA0, 0x43),
    });
    slide.disabled = true;
    slide.transition = Some(model::Transition {
        kind: model::TransitionKind::Block,
        duration_ms: 900,
        direction: model::Direction::Down,
    });
    slide
}

/// The presentation stored in `tests/fixtures/amazing-grace-v1.opp`.
pub(crate) fn sample() -> Presentation {
    let size = SlideSize::STANDARD;
    let mut welcome = Item::deck("Welcome", size, vec![styled_slide(size)]);
    welcome.transition = model::Transition {
        kind: model::TransitionKind::Fade,
        duration_ms: 1500,
        direction: model::Direction::Left,
    };
    let mut amazing_grace = item_from_text("amazing-grace", AMAZING_GRACE, SlideSize::WIDESCREEN);
    amazing_grace.info = model::DeckInfo {
        author: "John Newton".into(),
        copyright: "Public Domain".into(),
        ccli_number: Some(22025),
    };
    Presentation {
        items: vec![
            welcome,
            Item::divider("Sermon", Color::rgba(0x8B, 0x5C, 0xF6, 0xC0)),
            amazing_grace,
        ],
    }
}

/// A stored picture for the tests (the container doesn't read the
/// picture itself, so any bytes will do).
pub(crate) fn sample_image() -> StoredImage {
    let bytes = b"RIFF stands in for a WebP picture".to_vec();
    StoredImage {
        id: ImageId::of(&bytes),
        kind: model::ImageKind::WebP,
        width: 580,
        height: 580,
        bytes,
    }
}

/// What the fixtures carry: the sample picture, and a font.
pub(crate) fn fixture_attachments() -> crate::Attachments {
    crate::Attachments {
        fonts: vec![sample_font()],
        ..with_images(vec![sample_image()])
    }
}

/// A font file to carry; its bytes aren't read as a font here.
pub(crate) fn sample_font() -> crate::PackedFont {
    crate::PackedFont {
        name: "Made Up Sans.ttf".into(),
        bytes: b"stands in for a font file".to_vec(),
    }
}

/// Attachments with these pictures only.
pub(crate) fn with_images(images: Vec<StoredImage>) -> crate::Attachments {
    crate::Attachments {
        images,
        ..crate::Attachments::default()
    }
}

/// The library stored in `tests/fixtures/library-v1.oplib`.
pub(crate) fn sample_library() -> Library {
    Library {
        categories: vec!["Hymns".into(), "Empty".into()],
        decks: vec![
            model::LibraryDeck {
                title: "Amazing Grace".into(),
                category: Some("Hymns".into()),
                slide_size: SlideSize::WIDESCREEN,
                slides: model::slides_from_text(AMAZING_GRACE, SlideSize::WIDESCREEN),
                transition: model::Transition::default(),
                info: model::DeckInfo {
                    author: "John Newton".into(),
                    copyright: String::new(),
                    ccli_number: None,
                },
            },
            model::LibraryDeck {
                title: "Welcome".into(),
                category: None,
                slide_size: SlideSize::WIDE,
                slides: vec![styled_slide(SlideSize::WIDE)],
                transition: model::Transition {
                    kind: model::TransitionKind::Push,
                    duration_ms: 700,
                    direction: model::Direction::Right,
                },
                info: model::DeckInfo::default(),
            },
        ],
    }
}
