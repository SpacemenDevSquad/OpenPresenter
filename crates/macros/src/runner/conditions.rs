//! Whether a condition is true right now.

use crate::runner::variables::{Held, Variables, number_text, parse_number, plain_text};

/// What conditions are checked against (ADR-0014): the props on screen
/// (as the output engine reports them), the displays added in Settings,
/// and the screen each display is set to (missing: the default look).
#[derive(Debug, Default)]
pub struct Facts {
    /// The props on screen.
    pub props: Vec<protocol::PropShown>,
    /// The displays' labels.
    pub displays: Vec<String>,
    /// Each display's screen, by label.
    pub screens: std::collections::HashMap<String, i64>,
    /// The library's timers, by id: whether each is done (reached zero
    /// since it was last started or reset) and running (ADR-0014).
    pub timers: std::collections::HashMap<i64, (bool, bool)>,
}

/// A side of "is" as it is when checked: a variable's value in place of
/// the variable.
#[derive(Debug, Clone, PartialEq)]
enum Resolved {
    Variable(model::Variable),
    Timer(i64),
    Text(String),
    Number(f64),
}

impl Facts {
    /// Whether `condition` holds, with the run's `variables`:
    /// - a prop and a display: the prop is overlaying that display;
    /// - a prop and a screen: the prop is overlaying a display set to it;
    /// - a display and a screen: the display is set to it;
    /// - text and numbers: the same number, or the same text (case
    ///   ignored);
    /// - two of a kind: they are the same one.
    ///
    /// Either order reads the same; "is not" turns it around. A side left
    /// empty, nothing chosen, or a blank variable doesn't hold (nor does
    /// its "is not").
    pub fn holds(&self, condition: &model::Condition, variables: &Variables) -> bool {
        use model::Variable::{Display, Prop, Screen};
        // "timer T is done" / "is running" (ADR-0014); a timer not chosen,
        // or deleted, is neither.
        if let Some(check) = &condition.timer {
            let Some(timer) = variables.timer(&check.timer) else {
                return false;
            };
            let (done, running) = self.timers.get(&timer).copied().unwrap_or_default();
            return if check.running { running } else { done };
        }
        let side =
            |side: &Option<model::Side>| side.as_ref().and_then(|side| resolve(side, variables));
        let (Some(left), Some(right)) = (side(&condition.left), side(&condition.right)) else {
            return false;
        };
        let holds = match (&left, &right) {
            (Resolved::Variable(left), Resolved::Variable(right)) => match (left, right) {
                (Prop(Some(prop)), Display(display)) | (Display(display), Prop(Some(prop))) => {
                    self.overlaying(*prop, display)
                }
                (Prop(Some(prop)), Screen(Some(screen)))
                | (Screen(Some(screen)), Prop(Some(prop))) => self.displays.iter().any(|display| {
                    self.screen_of(display) == *screen && self.overlaying(*prop, display)
                }),
                (Display(display), Screen(Some(screen)))
                | (Screen(Some(screen)), Display(display)) => self.screen_of(display) == *screen,
                (left, right) => left == right,
            },
            (Resolved::Timer(left), Resolved::Timer(right)) => left == right,
            (Resolved::Text(_) | Resolved::Number(_), Resolved::Text(_) | Resolved::Number(_)) => {
                same_value(&left, &right)
            }
            _ => false,
        };
        holds != condition.negated
    }

    /// Whether prop `prop` is overlaying display `display`.
    fn overlaying(&self, prop: i64, display: &str) -> bool {
        self.props
            .iter()
            .any(|shown| shown.prop == prop && shown.place.on(display))
    }

    /// The screen display `display` is set to.
    fn screen_of(&self, display: &str) -> model::ScreenChoice {
        self.screens
            .get(display)
            .map_or(model::ScreenChoice::Default, |screen| {
                model::ScreenChoice::Screen(*screen)
            })
    }
}

/// A side as it is now; `None` when empty, nothing is chosen, or the
/// variable is blank.
fn resolve(side: &model::Side, variables: &Variables) -> Option<Resolved> {
    use model::Variable::{Display, Prop, Screen};
    let resolved = match side {
        model::Side::Variable(variable) => {
            let chosen = match variable {
                Display(display) => !display.is_empty(),
                Prop(prop) => prop.is_some(),
                Screen(screen) => screen.is_some(),
            };
            chosen.then(|| Resolved::Variable(variable.clone()))?
        }
        model::Side::Timer(timer) => Resolved::Timer((*timer)?),
        model::Side::Typed(text) if text.trim().is_empty() => return None,
        model::Side::Typed(text) => Resolved::Text(text.clone()),
        model::Side::Named(name) => match variables.get(name)? {
            Held::Text(text) => Resolved::Text(plain_text(text)),
            Held::Number(number) => Resolved::Number(*number),
            Held::Display(display) => Resolved::Variable(Display(display.clone())),
            Held::Prop(prop) => Resolved::Variable(Prop(Some(*prop))),
            Held::Screen(screen) => Resolved::Variable(Screen(Some(*screen))),
            Held::Timer(timer) => Resolved::Timer(*timer),
        },
    };
    Some(resolved)
}

/// Whether two texts or numbers are the same: as numbers if both read as
/// one, otherwise as text, case ignored.
fn same_value(left: &Resolved, right: &Resolved) -> bool {
    let text = |side: &Resolved| match side {
        Resolved::Text(text) => text.trim().to_string(),
        Resolved::Number(number) => number_text(*number),
        _ => String::new(),
    };
    let (left, right) = (text(left), text(right));
    match (parse_number(&left), parse_number(&right)) {
        (Some(left), Some(right)) => left == right,
        _ => left.to_lowercase() == right.to_lowercase(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runner/conditions.rs"]
mod tests;
