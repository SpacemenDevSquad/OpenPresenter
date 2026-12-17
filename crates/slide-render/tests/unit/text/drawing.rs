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
