//! Names the user gives displays (Settings → Displays → Edit), so they
//! are easy to tell apart in the live preview, macros and display capture.
//!
//! A display's label stays what finds it (ADR-0003): macros, screens and
//! the output engine keep using it. Each output of a split display has a
//! name of its own the same way, by its label. Only what the operator shows changes,
//! so the name is kept in the operator's settings (`display.name.<label>`),
//! and nothing goes through the protocol.

use crate::controller::Controller;
use crate::controller::output::splits::output_name;

/// Settings key prefix of a display's name; an empty value is no name.
const SETTING_PREFIX: &str = "display.name.";

impl Controller {
    /// What the operator calls the display or output labeled `label`: the
    /// user's name for it, or else its label (an output of a split display:
    /// "Front [Output 2]" for display "Front").
    pub(crate) fn display_name(&self, label: &str) -> String {
        if let Some(name) = self.saved_display_name(label) {
            return name;
        }
        match self.output_parent(label) {
            Some((display, number)) => output_name(&self.display_name(&display), number),
            None => label.to_string(),
        }
    }

    /// The name the user gave display or output `label`, if any.
    pub(crate) fn saved_display_name(&self, label: &str) -> Option<String> {
        if let Some(name) = self.display_names.borrow().get(label) {
            return name.clone();
        }
        let saved = self
            .database()
            .and_then(|database| {
                database
                    .setting(&format!("{SETTING_PREFIX}{label}"))
                    .ok()
                    .flatten()
            })
            .filter(|name| !name.is_empty());
        self.display_names
            .borrow_mut()
            .insert(label.to_string(), saved.clone());
        saved
    }

    /// Remembers display or output `label`'s name (`None`: no name).
    /// Returns false, having said why, if it couldn't be saved.
    pub(crate) fn store_display_name(&self, label: &str, name: Option<String>) -> bool {
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(
                &format!("{SETTING_PREFIX}{label}"),
                name.as_deref().unwrap_or_default(),
            )
        {
            crate::controller::window::show_error(
                "Couldn't rename the display",
                &error.to_string(),
            );
            return false;
        }
        self.display_names
            .borrow_mut()
            .insert(label.to_string(), name);
        true
    }

    /// Display `label`'s new name (its label again for no name), shown
    /// everywhere displays are.
    pub(crate) fn apply_display_rename(&mut self, label: &str, name: &str) {
        let name = name.trim();
        let kept = (!name.is_empty() && name != label).then(|| name.to_string());
        if !self.store_display_name(label, kept) {
            return;
        }
        self.show_displays();
        self.show_macro_canvas();
        self.show_live_section();
    }
}
