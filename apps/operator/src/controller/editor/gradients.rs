//! Gradients (ADR-0005): a color's pop-out turns it into one, and sets its
//! second color and its angle.

use crate::controller::Controller;
use crate::controller::editor::colors::{ColorTarget, show_color, to_model_color};
use crate::controller::editor::text_style::common;
use crate::ui::Looks;
use model::{Color, Element, Gradient};
use slint::ComponentHandle;

impl Controller {
    /// The pop-out's Gradient box: on, the second color starts as one that
    /// stands out from the first.
    pub fn editor_set_gradient(&mut self, target: ColorTarget, on: bool) {
        self.change_gradient(target, |color, gradient| {
            *gradient = on.then(|| gradient.unwrap_or_else(|| Gradient::from_color(color)));
        });
    }

    /// The gradient's second color was picked.
    pub fn editor_set_gradient_color(&mut self, target: ColorTarget, color: slint::Color) {
        self.set_gradient_end(target, to_model_color(color));
    }

    /// The second color's hex box changed: applied once it is a whole
    /// color.
    pub fn editor_set_gradient_hex(&mut self, target: ColorTarget, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.set_gradient_end(target, color);
        }
    }

    fn set_gradient_end(&mut self, target: ColorTarget, color: Color) {
        self.change_gradient(target, |_, gradient| {
            if let Some(gradient) = gradient {
                gradient.end = color;
            }
        });
    }

    /// The angle was typed: applied as soon as it is a number (the pop-out
    /// closes without saying so).
    pub fn editor_set_gradient_angle(&mut self, target: ColorTarget, text: &str) {
        let Some(angle) = parse_angle(text) else {
            return;
        };
        self.change_gradient(target, |_, gradient| {
            if let Some(gradient) = gradient {
                gradient.angle = angle;
            }
        });
    }

    /// Changes the gradient of one of the selected elements' colors
    /// (`change` gets the first color too), and saves.
    fn change_gradient(
        &mut self,
        target: ColorTarget,
        change: impl Fn(Color, &mut Option<Gradient>),
    ) {
        match target {
            ColorTarget::Fill => {
                self.change_outline(|outline| change(outline.fill, &mut outline.gradient));
            }
            ColorTarget::Shadow => self.change_text_style(|style| {
                change(style.shadow.color, &mut style.shadow.gradient);
            }),
            // Letters and outlines have one color.
            ColorTarget::Text
            | ColorTarget::Stroke
            | ColorTarget::LetterOutline
            | ColorTarget::Overtime => {}
        }
    }

    /// Shows the backgrounds' gradients in the pop-out. It offers one only
    /// if everything selected can have one. Returns whether they differ.
    pub(crate) fn show_fill_gradient(&self, selected: &[(usize, &Element)]) -> bool {
        let Some(ui) = self.ui.upgrade() else {
            return false;
        };
        let looks = ui.global::<Looks>();
        let allowed = selected
            .iter()
            .all(|(_, element)| element.can_have_gradient());
        looks.set_fill_gradient_allowed(allowed);
        let gradients: Vec<Option<Gradient>> = selected
            .iter()
            .map(|(_, element)| element.outline().gradient)
            .collect();
        let shown = ShownGradient::of(&gradients);
        looks.set_fill_gradient(shown.on);
        show_color(shown.end, |color, hex| {
            looks.set_fill_end(color);
            looks.set_fill_end_hex(hex);
        });
        looks.set_fill_angle(shown.angle.into());
        shown.mixed
    }
}

/// What the pop-out shows for several colors' gradients.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ShownGradient {
    /// Every one is a gradient.
    pub(crate) on: bool,
    /// The second color, if they have the same one.
    pub(crate) end: Option<Color>,
    /// The angle, or "" if they differ.
    pub(crate) angle: String,
    /// They aren't all the same.
    pub(crate) mixed: bool,
}

impl ShownGradient {
    pub(crate) fn of(gradients: &[Option<Gradient>]) -> Self {
        let some = || gradients.iter().flatten();
        Self {
            on: !gradients.is_empty() && gradients.iter().all(Option::is_some),
            end: common(some().map(|gradient| gradient.end)),
            angle: common(some().map(|gradient| gradient.angle))
                .map(|angle| angle.to_string())
                .unwrap_or_default(),
            mixed: common(gradients.iter().copied()).is_none() && !gradients.is_empty(),
        }
    }
}

/// A typed angle in whole degrees, as 0 to 359. `None` if it isn't a
/// number.
pub(crate) fn parse_angle(text: &str) -> Option<i32> {
    let text = text.trim().trim_end_matches('°').trim();
    text.parse::<i32>().ok().map(model::normalized_rotation)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/gradients.rs"]
mod tests;
