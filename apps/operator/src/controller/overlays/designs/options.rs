//! The size, fade and hidden kinds of a design.

use crate::controller::Controller;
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

    /// The SCREEN section's Override fade time checkbox (ADR-0010): on, the
    /// screen starts with the default transition time from Settings → Deck.
    pub fn set_design_fade_override(&mut self, on: bool) {
        let fade_ms = on.then(|| self.deck_defaults().transition.duration_ms);
        let Some(design) = self.current_design_mut() else {
            return;
        };
        if design.fade_ms.is_some() == on {
            return;
        }
        design.fade_ms = fade_ms;
        self.save_design();
        self.show_current_design();
    }

    /// Seconds were typed into the screen's fade time. Anything that isn't
    /// a number puts the field back.
    pub fn set_design_fade_text(&mut self, text: &str) {
        match crate::controller::settings::deck_defaults::parse_seconds(text) {
            Some(fade_ms) => self.set_design_fade(fade_ms),
            None => self.show_current_design(),
        }
    }

    /// The screen's (or prop's) fade time arrows: a tenth of a second.
    pub fn step_design_fade(&mut self, step: i32) {
        if let Some(fade_ms) = self.current_fade_ms() {
            self.set_design_fade(crate::controller::editor::deck_settings::stepped_fade(
                fade_ms, step,
            ));
        }
    }

    /// The fade time the field shows: a screen's override (`None` when it
    /// has none), or a prop's fade on and off (its default if not set,
    /// ADR-0014).
    pub(crate) fn current_fade_ms(&self) -> Option<u32> {
        let prop = self.design_kind() == Some(DesignKind::Prop);
        let design = self.current_design()?;
        if prop {
            Some(design.fade_ms.unwrap_or(model::PROP_FADE_MS))
        } else {
            design.fade_ms
        }
    }

    fn set_design_fade(&mut self, fade_ms: u32) {
        let prop = self.design_kind() == Some(DesignKind::Prop);
        let Some(design) = self.current_design_mut() else {
            return;
        };
        // A screen's override must be on first; a prop always has one.
        if (design.fade_ms.is_none() && !prop) || design.fade_ms == Some(fade_ms) {
            self.show_current_design();
            return;
        }
        design.fade_ms = Some(fade_ms);
        self.save_design();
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
