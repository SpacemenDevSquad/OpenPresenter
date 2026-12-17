//! What the tests beside it share.

use crate::color::Color;
use crate::designs::Design;
use crate::elements::element::Element;
use crate::elements::shapes::Rectangle;
use crate::frame::SlideSize;
use crate::slides::slide::slides_from_text;
use crate::text::style::TextSpan;
use crate::text::text_box::TextBox;

/// A theme with a picture-like rectangle and an import box (the
/// second element) holding `lines` lines.
pub(crate) fn theme_with_import_box(lines: u32) -> Design {
    let size = SlideSize::default();
    let mut theme = Design::new("Worship");
    theme
        .slide
        .elements
        .push(Element::Rectangle(Rectangle::new_on(size)));
    let mut text_box = TextBox::filling(size, "Sample lyrics");
    text_box.style.color = Color::rgb(0xFF, 0xD7, 0x00);
    text_box.spans.push(TextSpan {
        start: 0,
        end: 6,
        italic: Some(true),
        ..Default::default()
    });
    text_box.import_lines = Some(lines);
    theme.slide.elements.push(Element::Text(text_box));
    theme
}

pub(crate) fn texts(input: &str) -> Vec<String> {
    slides_from_text(input, SlideSize::default())
        .into_iter()
        .map(|slide| slide.text())
        .collect()
}
