use crate::renderer::SlideRenderer;
use crate::test_support::{
    HEIGHT, WIDTH, ink, lit, pixel, red_pixels, render_slide, styled, title_and_author,
};
use model::{Element, SlideSize, TextAlignment, TextBox, TextRaise, TextSpan, VerticalAlignment};

#[test]
fn text_is_clipped_to_the_slide() {
    let mut slide = styled("Overflowing", |_| {});
    slide.elements[0].frame_mut().x = -2000;
    slide.elements[0].frame_mut().width = 6000;
    let image = SlideRenderer::new()
        .render(&slide, SlideSize::STANDARD, WIDTH, HEIGHT)
        .expect("valid size");
    assert!(lit(&image).all(|(x, _)| (60..420).contains(&x)));
}

#[test]
fn text_has_its_color() {
    let slide = styled("Red", |style| style.color = model::Color::rgb(255, 0, 0));
    let image = render_slide(&slide);
    assert!(lit(&image).count() > 0);
    assert!(lit(&image).all(|(x, y)| {
        let [red, green, blue, _] = pixel(&image, x, y);
        red > 0 && green == 0 && blue == 0
    }));
}

#[test]
fn see_through_text_is_dimmer() {
    let solid = render_slide(&styled("Glass", |_| {}));
    let half = render_slide(&styled("Glass", |style| {
        style.color = model::Color::rgba(255, 255, 255, 128);
    }));
    let (solid, half) = (ink(&solid), ink(&half));
    assert!(
        half < solid * 6 / 10 && half > solid * 4 / 10,
        "{half} vs {solid}"
    );
}

#[test]
fn bold_uses_more_ink_than_thin() {
    let thin = render_slide(&styled("Weight", |style| style.weight = 100));
    let regular = render_slide(&styled("Weight", |style| style.weight = 400));
    let bold = render_slide(&styled("Weight", |style| style.weight = 900));
    assert!(ink(&thin) < ink(&regular), "thin vs regular");
    assert!(ink(&regular) < ink(&bold), "regular vs bold");
}

#[test]
fn italic_underline_and_strikethrough_change_the_drawing() {
    let plain = render_slide(&styled("Style", |_| {}));
    let italic = render_slide(&styled("Style", |style| style.italic = true));
    let underline = render_slide(&styled("Style", |style| style.underline = true));
    let strike = render_slide(&styled("Style", |style| style.strikethrough = true));
    assert_ne!(plain, italic);
    assert!(ink(&underline) > ink(&plain));
    assert!(ink(&strike) > ink(&plain));
    assert_ne!(underline, strike);
}

#[test]
fn alignment_moves_the_text() {
    let leftmost = |alignment| {
        let image = render_slide(&styled("Hi", |style| style.alignment = alignment));
        lit(&image).map(|(x, _)| x).min().expect("text drawn")
    };
    let left = leftmost(TextAlignment::Left);
    let center = leftmost(TextAlignment::Center);
    let right = leftmost(TextAlignment::Right);
    assert!(left < center && center < right, "{left} {center} {right}");
    // The box starts at 5% of 480 = 24 pixels.
    assert!((24..32).contains(&left), "{left}");
}

#[test]
fn text_boxes_have_backgrounds_and_outlines() {
    let plain = render_slide(&styled("Hi", |_| {}));
    let mut slide = styled("Hi", |_| {});
    let Element::Text(text_box) = &mut slide.elements[0] else {
        panic!("a text box");
    };
    text_box.fill = model::Color::rgb(0, 0, 200);
    text_box.stroke_width = 10;
    text_box.stroke_color = model::Color::rgb(255, 0, 0);
    let boxed = render_slide(&slide);
    // The corner of the box (5% in) is the outline's red, the inside
    // (away from the text) the fill's blue.
    assert_eq!(pixel(&boxed, 25, 14)[..3], [255, 0, 0]);
    assert_eq!(pixel(&boxed, 40, 30)[..3], [0, 0, 200]);
    assert_eq!(pixel(&plain, 40, 30)[..3], [0, 0, 0]);
}

#[test]
fn all_caps_draws_capitals() {
    let lower = render_slide(&styled("grace", |_| {}));
    let caps = render_slide(&styled("grace", |style| style.all_caps = true));
    let upper = render_slide(&styled("GRACE", |_| {}));
    assert_ne!(lower, caps);
    assert_eq!(caps, upper);
}

#[test]
fn a_styled_part_has_its_own_size_and_color() {
    let styled = render_slide(&title_and_author(|_| {}));
    let plain = render_slide(&title_and_author(|text_box| text_box.spans.clear()));
    assert!(red_pixels(&styled) > 0, "the author line is red");
    assert_eq!(red_pixels(&plain), 0);
    assert!(
        ink(&styled) < ink(&plain),
        "the smaller author line uses less ink"
    );
}

#[test]
fn vertical_alignment_moves_the_text() {
    let top_row = |alignment: VerticalAlignment| {
        let image = render_slide(&styled("Hello", |style| {
            style.vertical_alignment = alignment;
        }));
        lit(&image).map(|(_, y)| y).min().expect("text is drawn")
    };
    let top = top_row(VerticalAlignment::Top);
    let middle = top_row(VerticalAlignment::Middle);
    let bottom = top_row(VerticalAlignment::Bottom);
    assert!(top < middle && middle < bottom, "{top} {middle} {bottom}");
}

#[test]
fn line_spacing_moves_lines_apart_and_shrinks_autosized_text() {
    let height = |spacing: u32| {
        let slide = styled("One\ntwo\nthree", |style| {
            style.font_size = 100;
            style.line_spacing = spacing;
        });
        let image = render_slide(&slide);
        let rows: Vec<u32> = lit(&image).map(|(_, y)| y).collect();
        rows.iter().max().expect("ink") - rows.iter().min().expect("ink")
    };
    let (usual, double) = (height(100), height(200));
    // Two more line distances of 1.2 times 25 pixels.
    assert!((double - usual).abs_diff(60) <= 2, "{usual} {double}");
    let size = |spacing: u32| {
        let slide = styled("One\ntwo\nthree", |style| {
            style.autosize = true;
            style.line_spacing = spacing;
        });
        crate::SlideRenderer::new().fitted_font_sizes(&slide)[0]
    };
    assert!(size(200) < size(100));
}

/// Each line's top in "One / Two 2 / Three", the second "2" styled by
/// `change`.
fn line_tops(change: impl FnOnce(&mut TextSpan)) -> Vec<f32> {
    let mut text_box = TextBox::filling(SlideSize::WIDESCREEN, "One\nTwo 2\nThree");
    text_box.style.font_size = 100;
    let mut span = TextSpan {
        start: 8,
        end: 9,
        ..TextSpan::default()
    };
    change(&mut span);
    text_box.spans.push(span);
    let (buffer, _) = SlideRenderer::new().lay_out_box(&text_box, 1.0);
    buffer.layout_runs().map(|run| run.line_top).collect()
}

#[test]
fn small_and_lowered_parts_keep_the_line_height() {
    let plain = line_tops(|_| {});
    assert_eq!(plain.len(), 3);
    assert_eq!(
        line_tops(|span| span.raise = Some(TextRaise::Lowered)),
        plain
    );
    assert_eq!(
        line_tops(|span| span.raise = Some(TextRaise::Raised)),
        plain
    );
    assert_eq!(line_tops(|span| span.font_size = Some(40)), plain);
}
