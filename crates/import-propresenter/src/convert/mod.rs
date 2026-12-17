//! A ProPresenter slide as an OpenPresenter slide (ADR-0007): each text box
//! where it is and styled as it is (font, size, weight, italic, underline,
//! strikethrough, color, alignment, capitals, line spacing, shadow, letter
//! outline, background and outline, including parts of the text styled differently), shapes as rectangles,
//! and the slide's background color.
//!
//! The slide is built at ProPresenter's size and then scaled to the deck's
//! size (see [`deck_size`](crate::convert::size::deck_size)). What OpenPresenter can't show yet is counted in
//! [`Unsupported`], so the import can say so.

pub(crate) mod effects;
pub(crate) mod element;
pub(crate) mod size;
pub(crate) mod text_style;

use crate::convert::element::{color_of, convert_element};
use crate::proto;
use model::{Element, Frame, Rectangle, Slide, SlideSize};

/// Styling found on a song's slides that isn't imported, counted per kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unsupported {
    pub shadows: usize,
    pub rotation: usize,
    pub gradients: usize,
    pub pictures: usize,
    pub capitalization: usize,
}

impl Unsupported {
    /// The kinds found, in plain words.
    pub(crate) fn kinds(&self) -> Vec<&'static str> {
        [
            (self.shadows, "shadows of boxes"),
            (self.rotation, "rotated boxes (imported straight)"),
            (
                self.gradients,
                "round gradients and those of more than two colors (simplified)",
            ),
            (self.pictures, "picture backgrounds"),
            (self.capitalization, "small caps and title case"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(_, kind)| kind)
        .collect()
    }
}

/// The slide shown by a cue's slide action, if it has one.
fn base_slide(action: &proto::Action) -> Option<&proto::slide::Slide> {
    action
        .slide
        .as_ref()?
        .presentation
        .as_ref()?
        .base_slide
        .as_ref()
}

/// A cue as a slide made at `source` size and scaled to `deck`, and whether
/// the cue has media (pictures, video or audio, not imported).
pub(crate) fn convert_cue(
    cue: &proto::Cue,
    source: SlideSize,
    deck: SlideSize,
    unsupported: &mut Unsupported,
) -> (Slide, bool) {
    let mut elements = Vec::new();
    let mut has_media = false;
    for action in &cue.actions {
        has_media |= action.media.is_some();
        let Some(slide) = base_slide(action) else {
            continue;
        };
        if slide.draws_background_color
            && let Some(color) = &slide.background_color
        {
            let mut background = Rectangle::new_on(source);
            background.frame = Frame {
                x: 0,
                y: 0,
                width: source.width,
                height: source.height,
                rotation: 0,
            };
            background.fill = color_of(color, 1.0);
            background.stroke_width = 0;
            elements.push(Element::Rectangle(background));
        }
        for element in slide
            .elements
            .iter()
            .filter_map(|element| element.element.as_ref())
        {
            if let Some(converted) = convert_element(element, source, unsupported) {
                elements.push(converted);
            }
        }
    }
    let has_text = elements.iter().any(
        |element| matches!(element, Element::Text(text_box) if !text_box.text.trim().is_empty()),
    );
    let slide = if elements.is_empty() || (!has_text && has_media) {
        // Nothing to show (or only media): a blank slide to type on, so the
        // song keeps its order.
        Slide::blank(deck)
    } else {
        Slide {
            elements,
            ..Slide::default()
        }
        .scaled(source, deck)
    };
    (slide, has_media)
}

#[cfg(test)]
#[path = "../../tests/unit/convert.rs"]
mod tests;
