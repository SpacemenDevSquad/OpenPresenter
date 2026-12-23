use crate::renderer::RenderedSlide;
use crate::test_support::{lit, pixel, render_slide, styled};
use model::TextAlignment;

#[test]
fn justify_stretches_wrapped_lines_to_both_edges() {
    let text = "These words are long enough that they have to wrap onto more than one \
                    line of the slide at this size, so justify shows";
    let rightmost = |alignment| {
        let image = render_slide(&styled(text, |style| style.alignment = alignment));
        // The first line only: the top third of the text.
        let top = lit(&image).map(|(_, y)| y).min().expect("drawn");
        lit(&image)
            .filter(|(_, y)| *y < top + 10)
            .map(|(x, _)| x)
            .max()
            .expect("drawn")
    };
    let left = rightmost(TextAlignment::Left);
    let justified = rightmost(TextAlignment::Justify);
    assert!(justified > left, "{justified} vs {left}");
    // The box ends at 95% of 480 = 456 pixels.
    assert!(justified >= 450, "{justified}");
}

#[test]
fn justify_stretches_typed_lines_too() {
    // Lyrics: every line ends with a typed line break. Every line with
    // a space reaches both edges (5% and 95% of 480 = 24 and 456
    // pixels), the last one too; a single word can't stretch.
    let text = "Amazing grace how sweet\nThat saved a wretch\nlike me\nend";
    let image = render_slide(&styled(text, |style| {
        style.alignment = TextAlignment::Justify
    }));
    let lines = line_extents(&image);
    assert_eq!(lines.len(), 4, "{lines:?}");
    for (left, right) in &lines[..3] {
        assert!((24..32).contains(left), "{lines:?}");
        assert!(*right >= 450, "{lines:?}");
    }
    let (_, word_right) = lines[3];
    assert!(word_right < 200, "one word stays put: {lines:?}");
}

#[test]
fn justified_underlines_follow_the_words() {
    let text = "Amazing grace how sweet\nend";
    let plain = render_slide(&styled(text, |style| {
        style.alignment = TextAlignment::Justify
    }));
    let underlined = render_slide(&styled(text, |style| {
        style.alignment = TextAlignment::Justify;
        style.underline = true;
    }));
    let (_, plain_right) = line_extents(&plain)[0];
    let (_, underline_right) = line_extents(&underlined)[0];
    assert!(
        underline_right >= plain_right - 2,
        "{underline_right} vs {plain_right}"
    );
}

/// The leftmost and rightmost lit pixel of each line of text, top to
/// bottom (lines are separated by fully dark rows).
fn line_extents(image: &RenderedSlide) -> Vec<(u32, u32)> {
    let mut lines = Vec::new();
    let mut current: Option<(u32, u32)> = None;
    for y in 0..image.height {
        let lit: Vec<u32> = (0..image.width)
            .filter(|&x| pixel(image, x, y)[..3] != [0, 0, 0])
            .collect();
        match (lit.first(), lit.last(), current) {
            (Some(&first), Some(&last), Some((left, right))) => {
                current = Some((left.min(first), right.max(last)));
            }
            (Some(&first), Some(&last), None) => current = Some((first, last)),
            (None, _, Some(line)) => {
                lines.push(line);
                current = None;
            }
            _ => {}
        }
    }
    lines.extend(current);
    lines
}

/// The top and bottom rows of ink between columns `from` and `to`.
fn ink_rows(image: &crate::RenderedSlide, from: u32, to: u32) -> (u32, u32) {
    let rows: Vec<u32> = crate::test_support::lit(image)
        .filter(|&(x, _)| x >= from && x < to)
        .map(|(_, y)| y)
        .collect();
    let top = rows.iter().copied().min().expect("ink");
    let bottom = rows.iter().copied().max().expect("ink");
    (top, bottom)
}

#[test]
fn raised_text_is_small_and_above_the_line_and_lowered_text_below() {
    // "1", a raised "1" and a lowered "1", far apart on one line.
    let mut slide = crate::test_support::styled("1    1    1", |style| {
        style.font_size = 300;
        style.alignment = model::TextAlignment::Left;
    });
    let model::Element::Text(text_box) = &mut slide.elements[0] else {
        panic!("a text box");
    };
    let span = |start, raise| model::TextSpan {
        start,
        end: start + 1,
        raise: Some(raise),
        ..model::TextSpan::default()
    };
    text_box.spans = vec![
        span(5, model::TextRaise::Raised),
        span(10, model::TextRaise::Lowered),
    ];
    let image = crate::test_support::render_slide(&slide);
    let columns: Vec<u32> = crate::test_support::lit(&image).map(|(x, _)| x).collect();
    let (left, right) = (
        columns.iter().copied().min().expect("ink"),
        columns.iter().copied().max().expect("ink"),
    );
    let third = (right - left) / 3;
    let normal = ink_rows(&image, left, left + third);
    let raised = ink_rows(&image, left + third, left + 2 * third);
    let lowered = ink_rows(&image, left + 2 * third, right + 1);
    let height = |(top, bottom): (u32, u32)| bottom - top;
    assert!(
        height(raised) < height(normal),
        "smaller: {raised:?} {normal:?}"
    );
    assert!(height(lowered) < height(normal));
    assert!(raised.0 <= normal.0, "its top at the line's top or above");
    assert!(
        raised.1 < normal.1 - height(normal) / 3,
        "well above the line"
    );
    assert!(
        lowered.1 > normal.1,
        "below the line: {lowered:?} {normal:?}"
    );
}

/// "1", a raised "1" and a lowered "1", far apart on one line, at 300
/// pixels, each decorated by `decorate`.
fn three_levels(decorate: impl Fn(&mut model::TextStyle)) -> RenderedSlide {
    let mut slide = styled("1    1    1", |style| {
        style.font_size = 300;
        style.alignment = TextAlignment::Left;
        decorate(style);
    });
    let model::Element::Text(text_box) = &mut slide.elements[0] else {
        panic!("a text box");
    };
    let span = |start, raise| model::TextSpan {
        start,
        end: start + 1,
        raise: Some(raise),
        ..model::TextSpan::default()
    };
    text_box.spans = vec![
        span(5, model::TextRaise::Raised),
        span(10, model::TextRaise::Lowered),
    ];
    render_slide(&slide)
}

/// The columns of each of the three letters, from the undecorated text.
fn letter_columns(plain: &RenderedSlide) -> Vec<(u32, u32)> {
    let mut columns: Vec<u32> = lit(plain).map(|(x, _)| x).collect();
    columns.sort_unstable();
    columns.dedup();
    let mut letters: Vec<(u32, u32)> = Vec::new();
    for x in columns {
        match letters.last_mut() {
            Some((_, right)) if x <= *right + 20 => *right = x,
            _ => letters.push((x, x)),
        }
    }
    assert_eq!(letters.len(), 3, "{letters:?}");
    letters
}

#[test]
fn underlines_and_strikethroughs_follow_raised_and_lowered_text() {
    let plain = three_levels(|_| {});
    let letters = letter_columns(&plain);
    let rows = |image: &RenderedSlide, (left, right): (u32, u32)| ink_rows(image, left, right + 1);
    let normal = rows(&plain, letters[0]);
    let raised = rows(&plain, letters[1]);
    let lowered = rows(&plain, letters[2]);

    let underlined = three_levels(|style| style.underline = true);
    let normal_line = rows(&underlined, letters[0]).1;
    let raised_line = rows(&underlined, letters[1]).1;
    let lowered_line = rows(&underlined, letters[2]).1;
    assert!(
        normal_line > normal.1,
        "under the letter: {normal_line} {normal:?}"
    );
    assert!(
        raised_line < normal.1,
        "under the raised letter, above the line: {raised_line} {normal:?}"
    );
    assert!(raised_line > raised.1, "{raised_line} {raised:?}");
    assert!(lowered_line > normal_line, "{lowered_line} {normal_line}");

    // A strikethrough stays within each small letter's own height.
    let struck = three_levels(|style| style.strikethrough = true);
    for (letter, plain_rows) in [(letters[1], raised), (letters[2], lowered)] {
        let struck_rows = rows(&struck, letter);
        assert!(
            struck_rows.0 >= plain_rows.0 && struck_rows.1 <= plain_rows.1,
            "{struck_rows:?} within {plain_rows:?}"
        );
    }
}
