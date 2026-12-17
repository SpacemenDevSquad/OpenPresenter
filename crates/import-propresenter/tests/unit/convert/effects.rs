use crate::convert::Unsupported;
use crate::convert::element::convert_element;
use crate::proto::slide::{ColorStop, Fill, Gradient, GraphicsElement, Shadow};
use crate::proto::text::{Attributes, Paragraph, Text};
use crate::proto::{Color, Empty};
use crate::test_support::rtf;
use model::{Element, LetterOutline, SlideSize, TextBox};

const RED: Color = Color {
    red: 1.0,
    green: 0.0,
    blue: 0.0,
    alpha: 1.0,
};

fn convert(element: &GraphicsElement) -> (Element, Vec<&'static str>) {
    let mut unsupported = Unsupported::default();
    let converted = convert_element(element, SlideSize::WIDESCREEN, &mut unsupported);
    (converted.expect("something to show"), unsupported.kinds())
}

/// A text box in 60 pixel letters, changed.
fn text_box(change: impl FnOnce(&mut Text)) -> TextBox {
    let mut text = Text {
        rtf_data: rtf("Amazing grace"),
        ..Default::default()
    };
    change(&mut text);
    let (element, problems) = convert(&GraphicsElement {
        text: Some(text),
        ..Default::default()
    });
    assert!(problems.is_empty(), "{problems:?}");
    let Element::Text(text_box) = element else {
        panic!("a text box");
    };
    text_box
}

fn gradient(angle: f64, stops: &[(Color, f64)]) -> GraphicsElement {
    GraphicsElement {
        fill: Some(Fill {
            enable: true,
            gradient: Some(Gradient {
                kind: 0,
                angle,
                stops: stops
                    .iter()
                    .map(|(color, position)| ColorStop {
                        color: Some(color.clone()),
                        position: *position,
                    })
                    .collect(),
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn a_text_shadow_comes_over() {
    let shadow = |enable| {
        Some(Shadow {
            angle: 315.0,
            offset: 5.0,
            radius: 6.0,
            color: Some(RED),
            opacity: 0.5,
            enable,
        })
    };
    let style = text_box(|text| text.shadow = shadow(true)).style;
    assert!(style.shadow.on);
    // Down to the right, as ProPresenter's 315 degrees.
    assert_eq!(style.shadow.angle, 45);
    assert_eq!((style.shadow.distance, style.shadow.blur), (5, 6));
    assert_eq!(style.shadow.color, model::Color::rgba(255, 0, 0, 128));
    assert!(!text_box(|text| text.shadow = shadow(false)).style.shadow.on);
}

#[test]
fn a_letter_outline_is_the_half_outside_the_letters() {
    let outlined = |stroke_width| {
        text_box(|text| {
            text.attributes = Some(Attributes {
                stroke_width,
                stroke_color: Some(RED),
                ..Default::default()
            });
        })
        .style
        .letter_outline
    };
    // 10% of 60 pixels, half of it outside.
    let red = model::Color::rgb(255, 0, 0);
    for width in [10.0, -10.0] {
        assert_eq!(
            outlined(width),
            LetterOutline {
                width: 3,
                color: red
            }
        );
    }
    assert_eq!(outlined(0.5).width, 1, "thin, but there");
    assert!(!outlined(-0.0).shows());
}

#[test]
fn line_spacing_comes_over() {
    let spaced = |line_height_multiple, line_spacing| {
        text_box(|text| {
            text.attributes = Some(Attributes {
                paragraph_style: Some(Paragraph {
                    line_height_multiple,
                    line_spacing,
                    ..Default::default()
                }),
                ..Default::default()
            });
        })
        .style
        .line_spacing
    };
    assert_eq!(spaced(0.0, 0.0), 100, "unset");
    assert_eq!(spaced(1.5, 0.0), 150);
    // Lines of 60 pixel letters are 72 apart.
    assert_eq!(spaced(1.0, 18.0), 125);
    assert_eq!(spaced(0.01, 0.0), 30);
}

#[test]
fn a_gradient_comes_over() {
    let blue = Color {
        red: 0.0,
        blue: 1.0,
        ..RED
    };
    // The stops may be in any order.
    let (element, problems) = convert(&gradient(270.0, &[(blue.clone(), 1.0), (RED, 0.0)]));
    let outline = element.outline();
    assert_eq!(outline.fill, model::Color::rgb(255, 0, 0));
    let found = outline.gradient.expect("a gradient");
    assert_eq!(found.end, model::Color::rgb(0, 0, 255));
    assert_eq!(found.angle, 90, "top to bottom");
    assert!(problems.is_empty());
    // The first and last of three, and it says so.
    let green = Color {
        red: 0.0,
        green: 1.0,
        ..RED
    };
    let (element, problems) = convert(&gradient(0.0, &[(RED, 0.0), (green, 0.5), (blue, 1.0)]));
    assert_eq!(
        element.outline().gradient,
        Some(model::Gradient { angle: 0, ..found })
    );
    assert_eq!(problems.len(), 1);
}

#[test]
fn a_picture_background_is_still_reported() {
    let mut element = gradient(0.0, &[]);
    element.text = Some(Text {
        rtf_data: rtf("Amazing grace"),
        ..Default::default()
    });
    element.fill = Some(Fill {
        enable: true,
        media: Some(Empty {}),
        ..Default::default()
    });
    assert_eq!(convert(&element).1, ["picture backgrounds"]);
}
