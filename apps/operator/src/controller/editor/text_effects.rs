//! Line spacing, and what is drawn around letters: an outline and a shadow
//! (ADR-0005). They are always the whole text box's, never only the
//! selected characters'.

use crate::controller::Controller;
use crate::controller::editor::colors::show_color;
use crate::controller::editor::gradients::{ShownGradient, parse_angle};
use crate::controller::editor::text_style::common;
use crate::ui::Looks;
use model::{Gradient, TextBox, TextStyle};
use slint::ComponentHandle;

/// Which number of a text box a field sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextNumber {
    /// The distance between lines, in percent.
    LineSpacing,
    /// How wide the letters' outline is.
    OutlineWidth,
    /// How soft the shadow is.
    ShadowBlur,
    /// How far the shadow is from the letters.
    ShadowDistance,
    /// Which way the shadow falls, in degrees.
    ShadowAngle,
}

impl TextNumber {
    /// From the UI's number.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::LineSpacing),
            1 => Some(Self::OutlineWidth),
            2 => Some(Self::ShadowBlur),
            3 => Some(Self::ShadowDistance),
            4 => Some(Self::ShadowAngle),
            _ => None,
        }
    }

    /// The number in `style`.
    pub(crate) fn of(self, style: &TextStyle) -> i32 {
        match self {
            Self::LineSpacing => style.line_spacing as i32,
            Self::OutlineWidth => style.letter_outline.width as i32,
            Self::ShadowBlur => style.shadow.blur as i32,
            Self::ShadowDistance => style.shadow.distance as i32,
            Self::ShadowAngle => style.shadow.angle,
        }
    }

    /// Changes the number in `style`, kept within what makes sense.
    pub(crate) fn set(self, style: &mut TextStyle, value: i32) {
        let up_to = |most: i32| value.clamp(0, most) as u32;
        match self {
            Self::LineSpacing => style.line_spacing = value.clamp(30, 500) as u32,
            Self::OutlineWidth => style.letter_outline.width = up_to(200),
            Self::ShadowBlur => style.shadow.blur = up_to(400),
            Self::ShadowDistance => style.shadow.distance = up_to(1000),
            Self::ShadowAngle => style.shadow.angle = model::normalized_rotation(value),
        }
    }

    /// How much one press of the field's arrows changes it.
    fn step(self) -> i32 {
        match self {
            Self::LineSpacing => 5,
            Self::OutlineWidth | Self::ShadowBlur | Self::ShadowDistance => 1,
            Self::ShadowAngle => 15,
        }
    }
}

impl Controller {
    /// One of the number fields was typed in (applied on Enter or when
    /// left). Anything that isn't a number puts the field back.
    pub fn editor_set_text_number(&mut self, number: TextNumber, text: &str) {
        let value = match number {
            TextNumber::ShadowAngle => parse_angle(text),
            _ => text.trim().trim_end_matches('%').trim().parse().ok(),
        };
        match value {
            Some(value) => self.change_text_style(|style| number.set(style, value)),
            None => self.show_editor_toolbar(),
        }
    }

    /// A number field's arrows: each box's own number goes up or down.
    pub fn editor_step_text_number(&mut self, number: TextNumber, step: i32) {
        self.change_text_style(|style| {
            number.set(style, number.of(style) + step * number.step());
        });
    }

    /// The shadow's checkbox.
    pub fn editor_set_text_shadow(&mut self, on: bool) {
        self.change_text_style(|style| style.shadow.on = on);
    }

    /// Shows the line spacing, letter outline and shadow of the selected
    /// text boxes, and adds what differs between them to `mixed`.
    pub(crate) fn show_text_effects(&self, texts: &[(usize, &TextBox)], mixed: &mut Vec<&str>) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let looks = ui.global::<Looks>();
        let styles = || texts.iter().map(|(_, text_box)| &text_box.style);
        // Empty shows the field's "Multiple" hint.
        let mut number = |number: TextNumber, name| -> slint::SharedString {
            let value = common(styles().map(|style| number.of(style)));
            if value.is_none() {
                mixed.push(name);
            }
            value
                .map(|value| value.to_string())
                .unwrap_or_default()
                .into()
        };
        looks.set_line_spacing(number(TextNumber::LineSpacing, "line spacing"));
        looks.set_letter_outline_width(number(TextNumber::OutlineWidth, "letter outline"));
        // The shadow's settings only show (and only matter) while it is on.
        let on = common(styles().map(|style| style.shadow.on));
        looks.set_shadow(on.unwrap_or(false));
        if on == Some(true) {
            looks.set_shadow_blur(number(TextNumber::ShadowBlur, "shadow blur"));
            looks.set_shadow_distance(number(TextNumber::ShadowDistance, "shadow distance"));
            looks.set_shadow_angle(number(TextNumber::ShadowAngle, "shadow angle"));
        }
        let outline = common(styles().map(|style| style.letter_outline.color));
        looks.set_letter_outline_mixed(outline.is_none());
        show_color(outline, |color, hex| {
            looks.set_letter_outline_color(color);
            looks.set_letter_outline_hex(hex);
        });
        let color = common(styles().map(|style| style.shadow.color));
        looks.set_shadow_mixed(color.is_none());
        show_color(color, |color, hex| {
            looks.set_shadow_color(color);
            looks.set_shadow_hex(hex);
        });
        let gradients: Vec<Option<Gradient>> =
            styles().map(|style| style.shadow.gradient).collect();
        let gradient = ShownGradient::of(&gradients);
        looks.set_shadow_gradient(gradient.on);
        show_color(gradient.end, |color, hex| {
            looks.set_shadow_end(color);
            looks.set_shadow_end_hex(hex);
        });
        looks.set_shadow_gradient_angle(gradient.angle.into());
        if on.is_none() || color.is_none() || gradient.mixed {
            mixed.push("shadow");
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/text_effects.rs"]
mod tests;
