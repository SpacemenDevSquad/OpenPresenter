use crate::fonts::DEFAULT_FAMILY;
use crate::renderer::{RenderedSlide, SlideRenderer};
use crate::test_support::{
    autosized, lit, red_pixels, render, render_slide, styled, title_and_author,
};
use crate::text::autosize::has_wrapped_lines;
use cosmic_text::Wrap;
use model::Element;

fn fitted_size(text: &str) -> u32 {
    SlideRenderer::new().fitted_font_sizes(&autosized(text))[0]
}

/// True if any pixel outside the 5% margin is not pure black.
fn draws_outside_margins(image: &RenderedSlide) -> bool {
    let margin_x = (image.width as f32 * 0.05) as u32;
    let margin_y = (image.height as f32 * 0.05) as u32;
    lit(image).any(|(x, y)| {
        x < margin_x || x >= image.width - margin_x || y < margin_y || y >= image.height - margin_y
    })
}

#[test]
fn autosize_fills_the_box() {
    // One short word: as large as the box's height allows (972 / 1.2),
    // or as wide as it allows, whichever is smaller.
    let short = fitted_size("Hi");
    assert!(short > 300, "{short}");
    assert!(short <= 810, "{short}");
    let verse = "Amazing grace how sweet the sound\nThat saved a wretch like me\n\
                     I once was lost but now am found\nWas blind but now I see\n";
    let long = fitted_size(&verse.repeat(2));
    assert!(long < short / 3, "long {long}, short {short}");
}

#[test]
fn autosize_stays_between_its_smallest_and_largest_size() {
    let fitted = |text: &str, min: Option<u32>, max: Option<u32>| {
        let slide = styled(text, |style| {
            style.autosize = true;
            style.autosize_min = min;
            style.autosize_max = max;
        });
        SlideRenderer::new().fitted_font_sizes(&slide)[0]
    };
    let short = fitted("Hi", None, None);
    assert_eq!(fitted("Hi", None, Some(100)), 100, "capped by the largest");
    assert_eq!(
        fitted("Hi", Some(50), None),
        short,
        "the smallest doesn't shrink it"
    );
    let long = "Many words on many lines\n".repeat(40);
    let free = fitted(&long, None, None);
    assert!(free < 40, "{free}");
    assert_eq!(
        fitted(&long, Some(60), None),
        60,
        "never below the smallest"
    );
    assert_eq!(
        fitted("Hi", Some(90), Some(80)),
        90,
        "the smallest wins a mix-up"
    );
}

#[test]
fn autosize_keeps_typed_lines_unwrapped_when_it_can() {
    let text = "Amazing grace, how sweet the sound\nThat saved a wretch like me";
    let mut renderer = SlideRenderer::new();
    let slide = autosized(text);
    let size = renderer.fitted_font_sizes(&slide)[0];
    let Element::Text(text_box) = &slide.elements[0] else {
        panic!("a text box");
    };
    let buffer = renderer.layout(
        text_box,
        DEFAULT_FAMILY,
        size as f32,
        text_box.frame.width as f32,
        Wrap::Word,
    );
    assert!(!has_wrapped_lines(&buffer), "wrapped at {size}px");
}

#[test]
fn without_autosize_the_size_stays() {
    let slide = styled(&"word ".repeat(200), |_| {});
    assert_eq!(SlideRenderer::new().fitted_font_sizes(&slide), [108]);
}

#[test]
fn autosized_text_stays_inside_the_margins() {
    for text in [
        "Hi",
        "Amazing grace how sweet the sound\nThat saved a wretch like me",
        "One\nTwo\nThree\nFour\nFive\nSix\nSeven",
    ] {
        assert!(!draws_outside_margins(&render(text)), "{text:?}");
    }
}

#[test]
fn styled_parts_keep_their_ratio_with_autosize() {
    let slide = title_and_author(|text_box| text_box.style.autosize = true);
    let image = render_slide(&slide);
    assert!(red_pixels(&image) > 0);
    assert!(!draws_outside_margins(&image));
}
