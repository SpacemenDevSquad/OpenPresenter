//! The colors of elements.

use crate::controller::Controller;
use model::Color;

/// Which color of the selected elements a color field sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTarget {
    /// A text box's text.
    Text,
    /// An element's fill (a text box's background).
    Fill,
    /// An element's outline.
    Stroke,
    /// The outline around a text box's letters.
    LetterOutline,
    /// The shadow of a text box's letters.
    Shadow,
    /// A text box's color past zero, showing a timer (ADR-0010).
    Overtime,
}

impl ColorTarget {
    /// From the UI's number: 0 text, 1 fill, 2 outline, 3 letter outline,
    /// 4 shadow, 5 overtime.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::Text),
            1 => Some(Self::Fill),
            2 => Some(Self::Stroke),
            3 => Some(Self::LetterOutline),
            4 => Some(Self::Shadow),
            5 => Some(Self::Overtime),
            _ => None,
        }
    }
}

impl Controller {
    /// A color picked in the color picker.
    pub fn editor_set_color(&mut self, target: ColorTarget, color: slint::Color) {
        self.apply_color(target, to_model_color(color));
    }

    /// The hex box of a color field changed. Applied once it is a whole
    /// color (`#RRGGBB` or `#RRGGBBAA`); anything else waits for more
    /// typing.
    pub fn editor_set_color_hex(&mut self, target: ColorTarget, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.apply_color(target, color);
        }
    }

    fn apply_color(&mut self, target: ColorTarget, color: Color) {
        match target {
            ColorTarget::Text => self.change_text(
                |text_box| {
                    text_box.style.color = color;
                    text_box.clear_spans(|span| span.color = None);
                },
                |span, _| span.color = Some(color),
            ),
            ColorTarget::Fill => self.change_outline(|outline| outline.fill = color),
            ColorTarget::Stroke => self.change_outline(|outline| outline.stroke_color = color),
            ColorTarget::LetterOutline => {
                self.change_text_style(|style| style.letter_outline.color = color);
            }
            ColorTarget::Shadow => self.change_text_style(|style| style.shadow.color = color),
            ColorTarget::Overtime => self.editor_set_overtime_color(color),
        }
    }
}

/// Shows a color field: the color and its hex code, or an empty swatch
/// and hex box when the selected elements differ.
pub(crate) fn show_color(
    color: Option<Color>,
    show: impl FnOnce(slint::Color, slint::SharedString),
) {
    match color {
        Some(color) => show(to_slint_color(color), color.to_hex().into()),
        None => show(slint::Color::from_argb_u8(0, 0, 0, 0), Default::default()),
    }
}

/// A Slint color as a model color.
pub(crate) fn to_model_color(color: slint::Color) -> Color {
    Color::rgba(color.red(), color.green(), color.blue(), color.alpha())
}

/// A model color as a Slint color.
pub(crate) fn to_slint_color(color: Color) -> slint::Color {
    slint::Color::from_argb_u8(color.alpha, color.red, color.green, color.blue)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/colors.rs"]
mod tests;
