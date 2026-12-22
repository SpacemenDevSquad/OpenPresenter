//! The size, transition, and hidden kinds and classes of a design.

use crate::controller::Controller;
use crate::controller::settings::transitions::{TransitionChange, overridden};
use database::DesignKind;
use model::SlideSize;

impl Controller {
    /// The Aspect ratio box: resizes the design (its elements are scaled
    /// to the new shape, as for a deck).
    pub fn set_design_size(&mut self, preset: usize) {
        let Some((_, size)) = SlideSize::PRESETS.get(preset).copied() else {
            return;
        };
        self.editor_end_typing();
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.slide_size == size {
            return;
        }
        design.slide = design.slide.scaled(design.slide_size, size);
        design.slide_size = size;
        self.save_design();
        self.editor_refresh();
        self.show_current_design();
    }

    /// The PROP section's transition was changed (ADR-0014), in its
    /// menu's numbers (no Block).
    pub fn change_prop_transition(&mut self, change: TransitionChange) {
        if self.design_kind() != Some(DesignKind::Prop) {
            return;
        }
        let Some(design) = self.current_design_mut() else {
            return;
        };
        let mut transition = design.prop_transition();
        if change.made_in_prop_menu().apply(&mut transition) {
            design.transition = Some(transition);
            self.save_design();
        }
        self.show_current_design();
    }

    /// The transition the PROP section shows: the prop's (ADR-0014);
    /// other designs have none.
    pub(crate) fn current_prop_transition(&self) -> Option<model::Transition> {
        if self.design_kind() != Some(DesignKind::Prop) {
            return None;
        }
        Some(self.current_design()?.prop_transition())
    }

    /// The SCREEN section's "Override slide transitions" box (ADR-0010):
    /// ticked, every slide change on its displays uses the screen's own
    /// transition, starting from a fade.
    pub fn override_screen_transition(&mut self, on: bool) {
        if self.design_kind() != Some(DesignKind::Screen) {
            return;
        }
        let Some(design) = self.current_design_mut() else {
            return;
        };
        let own = overridden(design.transition, on, model::Transition::default());
        if design.transition != own {
            design.transition = own;
            self.save_design();
        }
        self.show_current_design();
    }

    /// The screen's own transition was changed (ADR-0010).
    pub fn change_screen_transition(&mut self, change: TransitionChange) {
        if self.design_kind() != Some(DesignKind::Screen) {
            return;
        }
        let Some(own) = self
            .current_design_mut()
            .and_then(|design| design.transition.as_mut())
        else {
            return;
        };
        if change.apply(own) {
            self.save_design();
        }
        self.show_current_design();
    }

    /// The SCREEN section's Hide slide checkbox (ADR-0010).
    pub fn set_design_hide_slide(&mut self, on: bool) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.hide_slide == on {
            return;
        }
        design.hide_slide = on;
        self.save_design();
        self.show_current_design();
    }

    /// A row of the screen's list of kinds to hide was ticked or unticked
    /// (ADR-0010): 0 "Select All" (every kind), then text boxes, shapes,
    /// images, videos and live inputs.
    pub fn set_design_hidden_kind(&mut self, row: usize, on: bool) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        let kinds = &mut design.hidden_kinds;
        match row {
            0 => {
                *kinds = if on {
                    model::HiddenKinds::ALL
                } else {
                    model::HiddenKinds::from_bits(0)
                };
            }
            1 => kinds.text = on,
            2 => kinds.shapes = on,
            3 => kinds.images = on,
            4 => kinds.videos = on,
            5 => kinds.live_inputs = on,
            _ => return,
        }
        self.save_design();
        self.show_current_design();
    }

    /// The SCREEN section's Hide slide content by class checkbox
    /// (ADR-0010).
    pub fn set_design_hide_by_class(&mut self, on: bool) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.hide_by_class == on {
            return;
        }
        design.hide_by_class = on;
        self.save_design();
        self.show_current_design();
    }

    /// A class was typed into the screen's list of classes to hide.
    pub fn add_design_hidden_class(&mut self, class: &str) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if add_class(&mut design.hidden_classes, class) {
            self.save_design();
        }
        self.show_current_design();
    }

    /// A class was deleted from the screen's list of classes to hide.
    pub fn remove_design_hidden_class(&mut self, row: usize) {
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if row >= design.hidden_classes.len() {
            return;
        }
        design.hidden_classes.remove(row);
        self.save_design();
        self.show_current_design();
    }
}

/// Adds `class` (without spaces at its ends) to `classes`, unless it is
/// blank or already there. Returns whether it was added.
fn add_class(classes: &mut Vec<String>, class: &str) -> bool {
    let class = class.trim();
    if class.is_empty() || classes.iter().any(|known| known == class) {
        return false;
    }
    classes.push(class.to_string());
    true
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/overlays/designs/options.rs"]
mod tests;
