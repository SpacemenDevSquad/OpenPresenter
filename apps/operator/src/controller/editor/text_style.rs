//! How text looks.

use crate::controller::Controller;
use model::{Element, TextAlignment, TextBox, TextRaise, TextStyle, VerticalAlignment};

impl Controller {
    /// The I button.
    pub fn editor_set_italic(&mut self, on: bool) {
        self.change_text_or_next(
            |text_box| {
                text_box.style.italic = on;
                text_box.clear_spans(|span| span.italic = None);
            },
            |span, _| span.italic = Some(on),
        );
    }

    /// The U button.
    pub fn editor_set_underline(&mut self, on: bool) {
        self.change_text_or_next(
            |text_box| {
                text_box.style.underline = on;
                text_box.clear_spans(|span| span.underline = None);
            },
            |span, _| span.underline = Some(on),
        );
    }

    /// The S button.
    pub fn editor_set_strikethrough(&mut self, on: bool) {
        self.change_text_or_next(
            |text_box| {
                text_box.style.strikethrough = on;
                text_box.clear_spans(|span| span.strikethrough = None);
            },
            |span, _| span.strikethrough = Some(on),
        );
    }

    /// The raised (1) and lowered (2) buttons; 0 puts the text back on
    /// the line.
    pub fn editor_set_raise(&mut self, raise: i32) {
        let raise = match raise {
            1 => TextRaise::Raised,
            2 => TextRaise::Lowered,
            _ => TextRaise::Normal,
        };
        self.change_text_or_next(
            |text_box| {
                text_box.style.raise = raise;
                text_box.clear_spans(|span| span.raise = None);
            },
            |span, _| span.raise = Some(raise),
        );
    }

    /// The "All caps" checkbox.
    pub fn editor_set_all_caps(&mut self, on: bool) {
        self.change_text_style(|style| style.all_caps = on);
    }

    /// Left (0), center (1), right (2) or justify (3).
    pub fn editor_set_alignment(&mut self, alignment: i32) {
        let alignment = match alignment {
            0 => TextAlignment::Left,
            2 => TextAlignment::Right,
            3 => TextAlignment::Justify,
            _ => TextAlignment::Center,
        };
        self.change_text_style(|style| style.alignment = alignment);
    }

    /// Top (0), middle (1) or bottom (2) of the box.
    pub fn editor_set_vertical_alignment(&mut self, alignment: i32) {
        let alignment = match alignment {
            0 => VerticalAlignment::Top,
            2 => VerticalAlignment::Bottom,
            _ => VerticalAlignment::Middle,
        };
        self.change_text_style(|style| style.vertical_alignment = alignment);
    }

    /// Changes the style of every selected text box and saves at once.
    pub(crate) fn change_text_style(&mut self, change: impl Fn(&mut TextStyle)) {
        self.change_text_boxes(|text_box| change(&mut text_box.style));
    }

    /// Changes a text setting: for the selected characters while typing
    /// with text selected (`part`, ADR-0006), otherwise for the whole of
    /// every selected text box (`whole`). Saves at once.
    pub(crate) fn change_text(
        &mut self,
        whole: impl Fn(&mut TextBox),
        part: impl Fn(&mut model::TextSpan, &TextStyle),
    ) {
        let Some((index, range)) = self.text_selection() else {
            self.change_text_boxes(whole);
            return;
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            text_box.style_range(range, part);
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }

    /// Changes every selected text box and saves at once.
    fn change_text_boxes(&mut self, change: impl Fn(&mut TextBox)) {
        let selected = self.editor.selected.clone();
        self.change_text_boxes_at(&selected, change);
    }

    /// Changes the text boxes at `indices` and saves at once.
    pub(crate) fn change_text_boxes_at(
        &mut self,
        indices: &[usize],
        change: impl Fn(&mut TextBox),
    ) {
        let selected = indices.to_vec();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let mut changed = false;
        for index in selected {
            if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
                change(text_box);
                changed = true;
            }
        }
        if changed {
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }
}

/// What a field shows when the selection's values differ.
pub(crate) const MULTIPLE: &str = "Multiple";

pub(crate) fn common<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

pub(crate) fn alignment_index(alignment: TextAlignment) -> i32 {
    match alignment {
        TextAlignment::Left => 0,
        TextAlignment::Center => 1,
        TextAlignment::Right => 2,
        TextAlignment::Justify => 3,
    }
}

pub(crate) fn vertical_alignment_index(alignment: VerticalAlignment) -> i32 {
    match alignment {
        VerticalAlignment::Top => 0,
        VerticalAlignment::Middle => 1,
        VerticalAlignment::Bottom => 2,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/text_style.rs"]
mod tests;
