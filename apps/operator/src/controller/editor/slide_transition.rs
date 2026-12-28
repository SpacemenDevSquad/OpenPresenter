//! A slide's own transition into it, instead of its deck's (ADR-0005).

use crate::controller::Controller;
use crate::controller::settings::transitions::{ShownTransition, TransitionChange, overridden};
use crate::ui::Editor;
use slint::ComponentHandle;

impl Controller {
    /// The Slides tab's "Override deck transition" box was ticked or
    /// cleared.
    pub fn editor_override_transition(&mut self, on: bool) {
        let Some((_, _, deck_transition)) = self.editor_deck_mut() else {
            return;
        };
        let deck_transition = *deck_transition;
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let own = overridden(slide.transition, on, deck_transition);
        if slide.transition != own {
            slide.transition = own;
            self.save_edits();
        }
        self.show_editor_slide_transition();
    }

    /// The slide's own transition was changed on the Slides tab.
    pub fn editor_change_slide_transition(&mut self, change: TransitionChange) {
        // A prop or theme has no transitions (its slide isn't a deck's).
        if self.editor.overlays_mode {
            return;
        }
        let Some(own) = self
            .editor_slide_mut()
            .and_then(|slide| slide.transition.as_mut())
        else {
            return;
        };
        if change.apply(own) {
            self.save_edits();
        }
        self.show_editor_slide_transition();
    }

    /// Shows the edited slide's own transition on the Slides tab (its
    /// settings are hidden while it has none).
    pub(crate) fn show_editor_slide_transition(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let own = (!self.editor.overlays_mode)
            .then(|| self.editor_slide().and_then(|slide| slide.transition))
            .flatten();
        editor.set_slide_transition_on(own.is_some());
        let shown = ShownTransition::of(&own.unwrap_or_default());
        editor.set_slide_transition(shown.kind);
        editor.set_slide_transition_time(shown.time.into());
        editor.set_slide_direction(shown.direction);
    }
}
