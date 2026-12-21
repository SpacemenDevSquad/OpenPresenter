//! Whether a condition is true right now.

/// What conditions are checked against (ADR-0014): the props on screen
/// (as the output engine reports them), the displays added in Settings,
/// and the screen each display is set to (missing: the default look).
#[derive(Debug, Default)]
pub(crate) struct Facts {
    pub props: Vec<protocol::PropShown>,
    pub displays: Vec<String>,
    pub screens: std::collections::HashMap<String, i64>,
    /// The library's timers, by id: whether each is done (reached zero
    /// since it was last started or reset) and running (ADR-0014).
    pub timers: std::collections::HashMap<i64, (bool, bool)>,
}

impl Facts {
    /// Whether `condition` holds:
    /// - a prop and a display: the prop is overlaying that display;
    /// - a prop and a screen: the prop is overlaying a display set to it;
    /// - a display and a screen: the display is set to it;
    /// - two of a kind: they are the same one.
    ///
    /// Either order reads the same; "is not" turns it around. A side left
    /// empty, or nothing chosen, doesn't hold (nor does its "is not").
    pub(crate) fn holds(&self, condition: &model::Condition) -> bool {
        use model::Variable::{Display, Prop, Screen};
        // "timer T is done" / "is running" (ADR-0014); a timer not chosen,
        // or deleted, is neither.
        if let Some(check) = &condition.timer {
            let Some(timer) = &check.timer else {
                return false;
            };
            let (done, running) = self.timers.get(timer).copied().unwrap_or_default();
            return if check.running { running } else { done };
        }
        let (Some(left), Some(right)) = (&condition.left, &condition.right) else {
            return false;
        };
        let chosen = |variable: &model::Variable| match variable {
            Display(display) => !display.is_empty(),
            Prop(prop) => prop.is_some(),
            Screen(screen) => screen.is_some(),
        };
        if !chosen(left) || !chosen(right) {
            return false;
        }
        let holds =
            match (left, right) {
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

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/runner/conditions.rs"]
mod tests;
