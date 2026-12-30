//! Slides.

use crate::elements::element::Element;
use crate::frame::SlideSize;
use crate::slides::actions::SlideAction;
use crate::slides::labels::SlideLabel;
use crate::tag::Tag;
use crate::text::text_box::TextBox;
use crate::transitions::Transition;
use serde::{Deserialize, Serialize};

/// One slide: what is shown on screen at a time.
///
/// A slide is a list of [`Element`]s on black, drawn in order: later
/// elements are on top, including videos (ADR-0011).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Slide {
    /// The slide's elements, back to front.
    pub elements: Vec<Element>,
    /// The section label the slide belongs to (Verse 1, Chorus…), shown
    /// only in the operator window, never on screen (ADR-0005).
    pub label: Option<SlideLabel>,
    /// Disabled (ADR-0005): it never goes live; Next and Previous skip it.
    /// It can still be edited, and shows dimmed in the operator window.
    pub disabled: bool,
    /// The slide's own transition into it, instead of its deck's
    /// (ADR-0005). `None` uses the deck's.
    pub transition: Option<Transition>,
    /// What it does when it goes live, in order (ADR-0005).
    pub actions: Vec<SlideAction>,
    /// Its name while open, never saved (ADR-0024).
    #[serde(skip)]
    pub tag: Tag,
}

impl Slide {
    /// A blank slide of `size`: one empty text box filling it, ready to
    /// type into.
    pub fn blank(size: SlideSize) -> Self {
        Self::from_text("", size)
    }

    /// A slide with `text` in one box that fills a slide of `size`.
    pub fn from_text(text: impl Into<String>, size: SlideSize) -> Self {
        Self {
            tag: Tag::new(),
            elements: vec![Element::Text(TextBox::filling(size, text))],
            label: None,
            disabled: false,
            transition: None,
            actions: Vec::new(),
        }
    }

    /// The transition into this slide in a deck whose transition is
    /// `deck_transition`: the slide's own if it has one (ADR-0005).
    pub fn transition_into(&self, deck_transition: Transition) -> Transition {
        self.transition.unwrap_or(deck_transition)
    }

    /// The slide's text boxes, back to front.
    pub fn text_boxes(&self) -> impl Iterator<Item = &TextBox> {
        self.elements.iter().filter_map(|element| match element {
            Element::Text(text_box) => Some(text_box),
            Element::Rectangle(_)
            | Element::Image(_)
            | Element::Ellipse(_)
            | Element::Shape(_)
            | Element::Line(_)
            | Element::Video(_)
            | Element::Audio(_)
            | Element::LiveInput(_) => None,
        })
    }

    /// Splits the slide in two at byte `at` of its text box `element`
    /// (Reflow's Insert Slide Break, ADR-0006). This slide keeps the text
    /// before it; the returned slide looks the same (background, other
    /// elements, styles) with the text after it, no section label or
    /// actions, and not disabled. The slide's other text boxes keep their text on both. A
    /// line break at the split goes (splitting between lines). `None` if
    /// `element` isn't a text box.
    pub fn split_at(&mut self, element: usize, at: usize) -> Option<Slide> {
        let Some(Element::Text(text_box)) = self.elements.get_mut(element) else {
            return None;
        };
        let mut after = text_box.split_off(at);
        // Split between lines: the line break at the split goes.
        if let Some(trimmed) = text_box.text.strip_suffix('\n') {
            let trimmed = trimmed.to_string();
            text_box.set_text(trimmed);
        } else if let Some(trimmed) = after.text.strip_prefix('\n') {
            let trimmed = trimmed.to_string();
            after.set_text(trimmed);
        }
        let mut next = self.clone();
        next.elements[element] = Element::Text(after);
        next.label = None;
        next.disabled = false;
        // Its actions stay with the slide that goes live first.
        next.actions.clear();
        Some(next)
    }

    /// Joins `next` onto this slide (Reflow's Backspace at the start of a
    /// slide, ADR-0006): each of its text boxes' text goes, on a new line,
    /// into this slide's text box in the same place among the text boxes;
    /// text of boxes this slide doesn't have goes into its last text box.
    /// Apart from `next`'s text box number `joining` (counted among its
    /// text boxes: the one the join was asked from), a box whose text is
    /// the same on both slides stays as it is: a split copies the other
    /// boxes, so joining back gives the slide it was split from.
    /// The rest of `next` (its look) is dropped. A slide without text boxes
    /// takes `next`'s whole text into nothing: it returns false then, and
    /// nothing changes.
    pub fn merge(&mut self, next: &Slide, joining: usize) -> bool {
        let indices: Vec<usize> = self
            .elements
            .iter()
            .enumerate()
            .filter(|(_, element)| matches!(element, Element::Text(_)))
            .map(|(index, _)| index)
            .collect();
        let Some(&last) = indices.last() else {
            return next.text_boxes().all(|text_box| text_box.text.is_empty());
        };
        for (position, incoming) in next.text_boxes().enumerate() {
            let target = indices.get(position).copied().unwrap_or(last);
            if let Some(Element::Text(text_box)) = self.elements.get_mut(target)
                && (position == joining || text_box.text != incoming.text)
            {
                text_box.append(incoming);
            }
        }
        true
    }

    /// All the slide's text, box after box, separated by line breaks. Used
    /// for search and for labels where there is no image yet.
    pub fn text(&self) -> String {
        self.text_boxes()
            .map(|text_box| text_box.text.as_str())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The slide as it should look on slides of size `to`, when it was made
    /// for `from`: positions and sizes are stretched to match, and font
    /// sizes, outlines and corners follow the smaller of the two stretches
    /// so text still fits.
    pub fn scaled(&self, from: SlideSize, to: SlideSize) -> Self {
        if from == to || from.width == 0 || from.height == 0 {
            return self.clone();
        }
        let scale_x = f64::from(to.width) / f64::from(from.width);
        let scale_y = f64::from(to.height) / f64::from(from.height);
        let scale = scale_x.min(scale_y);
        Self {
            tag: Tag::new(),
            elements: self
                .elements
                .iter()
                .map(|element| element.scaled(scale_x, scale_y, scale))
                .collect(),
            label: self.label.clone(),
            disabled: self.disabled,
            transition: self.transition,
            actions: Vec::new(),
        }
    }
}

/// Splits plain text into slides of `size`, each with one text box that
/// fills the slide (see [`TextBox::filling`]). One or more blank lines start
/// a new slide.
///
/// - A line that contains only whitespace counts as blank.
/// - Both `\n` and `\r\n` line endings are accepted (files saved on Windows).
/// - Trailing whitespace is removed from each line; leading whitespace is kept.
/// - Text with no non-blank lines gives no slides.
pub fn slides_from_text(text: &str, size: SlideSize) -> Vec<Slide> {
    let mut slides = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            if !current.is_empty() {
                slides.push(Slide::from_text(std::mem::take(&mut current), size));
            }
            continue;
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
    }
    if !current.is_empty() {
        slides.push(Slide::from_text(current, size));
    }
    slides
}

#[cfg(test)]
#[path = "../../tests/unit/slides/slide.rs"]
mod tests;
