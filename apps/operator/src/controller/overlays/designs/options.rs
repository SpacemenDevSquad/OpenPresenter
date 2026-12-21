//! The size, transition and hidden kinds of a design.

use crate::controller::Controller;
use crate::controller::settings::transitions::TransitionChange;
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
    /// images and videos.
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
            _ => return,
        }
        self.save_design();
        self.show_current_design();
    }
}
