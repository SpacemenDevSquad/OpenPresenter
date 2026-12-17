use crate::SlideRenderer;
use crate::test_support::{HEIGHT, WIDTH, encode_png, ink, lit, pixel, render_slide, styled};
use model::{Color, Element, Gradient, LetterOutline, Slide, TextShadow, TextStyle};

/// The bounds (left, top, right, bottom) of what isn't black.
fn bounds(slide: &Slide) -> (u32, u32, u32, u32) {
    let image = render_slide(slide);
    lit(&image).fold((WIDTH, HEIGHT, 0, 0), |found, (x, y)| {
        (
            found.0.min(x),
            found.1.min(y),
            found.2.max(x),
            found.3.max(y),
        )
    })
}

/// Invisible letters, so that only what is around them shows.
fn words(change: impl FnOnce(&mut TextStyle)) -> Slide {
    styled("Holy\nholy", |style| {
        style.font_size = 200;
        style.color = Color::rgba(0, 0, 0, 0);
        change(style);
    })
}

fn white_shadow(style: &mut TextStyle) {
    style.shadow = TextShadow {
        on: true,
        color: Color::WHITE,
        blur: 0,
        distance: 0,
        ..TextShadow::default()
    };
}

#[test]
fn an_outline_reaches_its_width_around_the_letters() {
    let plain = bounds(&words(|style| style.color = Color::WHITE));
    let outlined = bounds(&words(|style| {
        style.letter_outline = LetterOutline {
            width: 20,
            color: Color::WHITE,
        };
    }));
    // 20 slide pixels are 5 here.
    for (plain, outlined) in [
        (plain.0, outlined.0 + 5),
        (plain.1, outlined.1 + 5),
        (plain.2, outlined.2 - 5),
        (plain.3, outlined.3 - 5),
    ] {
        assert!(plain.abs_diff(outlined) <= 1, "{plain} {outlined}");
    }
}

#[test]
fn a_shadow_is_the_shape_of_the_text_moved_its_way() {
    let text = bounds(&words(|style| style.color = Color::WHITE));
    let moved = |angle| {
        bounds(&words(|style| {
            white_shadow(style);
            style.shadow.distance = 40;
            style.shadow.angle = angle;
        }))
    };
    // 40 slide pixels are 10 here.
    let right = moved(0);
    assert_eq!((right.0, right.1), (text.0 + 10, text.1));
    let down = moved(90);
    assert_eq!((down.0, down.1), (text.0, text.1 + 10));
    let up = moved(270);
    assert_eq!((up.0, up.1), (text.0, text.1 - 10));
}

#[test]
fn a_blurred_shadow_is_wider_and_fainter() {
    let sharp = words(white_shadow);
    let soft = words(|style| {
        white_shadow(style);
        style.shadow.blur = 40;
    });
    assert!(bounds(&soft).0 < bounds(&sharp).0);
    let brightest = |slide: &Slide| {
        let image = render_slide(slide);
        lit(&image)
            .map(|(x, y)| pixel(&image, x, y)[0])
            .max()
            .expect("a shadow")
    };
    assert_eq!(brightest(&sharp), 255);
    assert!(brightest(&soft) < 250);
}

#[test]
fn a_shadow_can_be_a_gradient_and_an_off_one_draws_nothing() {
    let slide = words(|style| {
        white_shadow(style);
        style.shadow.color = Color::rgb(255, 0, 0);
        style.shadow.gradient = Some(Gradient {
            end: Color::rgb(0, 0, 255),
            angle: 0,
        });
    });
    let image = render_slide(&slide);
    let (left, _, right, _) = bounds(&slide);
    let amount = |x: u32, channel: usize| -> u32 {
        (0..HEIGHT)
            .map(|y| u32::from(pixel(&image, x, y)[channel]))
            .sum()
    };
    assert!(amount(left + 3, 0) > 2 * amount(left + 3, 2));
    assert!(amount(right - 3, 2) > 2 * amount(right - 3, 0));
    let off = words(|style| {
        white_shadow(style);
        style.shadow.on = false;
    });
    assert_eq!(ink(&render_slide(&off)), 0);
}

#[test]
fn an_element_alone_has_room_for_its_shadow() {
    let mut slide = styled("Wide words", |style| {
        style.font_size = 200;
        style.color = Color::rgba(0, 0, 0, 0);
        white_shadow(style);
        style.shadow.distance = 300;
        style.shadow.angle = 90;
    });
    let Element::Text(text_box) = &mut slide.elements[0] else {
        unreachable!()
    };
    text_box.frame.y = 420;
    (text_box.frame.width, text_box.frame.height) = (1600, 240);
    let element = slide.elements[0].clone();
    let margin = element.overhang();
    let mut renderer = SlideRenderer::new();
    let whole = renderer
        .render_whole_element(&element, 1600 + 2 * margin, 240 + 2 * margin)
        .expect("valid size");
    let cut = renderer
        .render_element(&element, 1600, 240)
        .expect("valid size");
    assert!(ink(&whole) > 10 * ink(&cut).max(1));
    // Turned halfway round, the shadow is above the box.
    let mut turned = slide.clone();
    turned.elements[0].frame_mut().rotation = 180;
    let (_, below, ..) = bounds(&slide);
    let (_, above, ..) = bounds(&turned);
    assert!(above < below, "{above} {below}");
}

#[test]
fn snapshot_shadow_outline_and_spacing() {
    let mut slide = styled("Amazing grace,\nhow sweet\nthe sound", |style| {
        style.font_size = 150;
        style.line_spacing = 130;
        style.underline = false;
        style.color = Color::rgb(0xFF, 0xE0, 0x66);
        style.letter_outline = LetterOutline {
            width: 8,
            color: Color::rgb(0x8B, 0x1A, 0x1A),
        };
        style.shadow = TextShadow {
            on: true,
            color: Color::BLACK,
            gradient: Some(Gradient {
                end: Color::rgb(0x3B, 0x6B, 0xFF),
                angle: 0,
            }),
            blur: 12,
            distance: 24,
            angle: 45,
        };
    });
    let Element::Text(text_box) = &mut slide.elements[0] else {
        unreachable!()
    };
    text_box.fill = Color::WHITE;
    text_box.gradient = Some(Gradient {
        end: Color::rgb(0x80, 0x90, 0xA0),
        angle: 90,
    });
    insta::assert_binary_snapshot!(".png", encode_png(&render_slide(&slide)));
}

/// How long a verse filling the slide takes with and without its effects
/// (slides are drawn ahead of time on a background thread). Run by hand:
/// `cargo test --release -p slide-render effects_draw_time -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand"]
fn effects_draw_time() {
    let verse = "Amazing grace, how sweet the sound\nThat saved a wretch like me\n\
        I once was lost, but now am found\nWas blind, but now I see";
    let outline = LetterOutline {
        width: 6,
        color: Color::BLACK,
    };
    let shadow = |blur| TextShadow {
        on: true,
        blur,
        ..TextShadow::default()
    };
    let nothing = (LetterOutline::default(), TextShadow::default());
    for (name, (letter_outline, shadow)) in [
        ("plain", nothing),
        ("outline", (outline, nothing.1)),
        ("shadow", (nothing.0, shadow(8))),
        ("wide shadow", (nothing.0, shadow(60))),
        ("both", (outline, shadow(8))),
    ] {
        let slide = styled(verse, |style| {
            style.font_size = 100;
            style.letter_outline = letter_outline;
            style.shadow = shadow;
        });
        for (width, height) in [(320, 180), (1920, 1080), (3840, 2160)] {
            let mut renderer = SlideRenderer::new();
            let mut best = std::time::Duration::MAX;
            for _ in 0..5 {
                let started = std::time::Instant::now();
                renderer
                    .render(&slide, model::SlideSize::WIDESCREEN, width, height)
                    .expect("draws");
                best = best.min(started.elapsed());
            }
            println!("{name} at {width}x{height}: {best:.1?}");
        }
    }
}
