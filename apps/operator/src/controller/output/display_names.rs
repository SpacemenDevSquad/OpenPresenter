//! Names the user gives displays (Settings → Displays → Edit), so they
//! are easy to tell apart in the live preview, macros and display capture.
//!
//! A display's label stays what finds it (ADR-0003): macros, screens and
//! the output engine keep using it. Only what the operator shows changes,
//! so the name is kept in the operator's settings (`display.name.<label>`),
//! and nothing goes through the protocol.

use crate::controller::Controller;
use crate::ui;
use slint::ComponentHandle;

/// Settings key prefix of a display's name; an empty value is no name.
const SETTING_PREFIX: &str = "display.name.";

impl Controller {
    /// What the operator calls the display labeled `label`: the user's
    /// name for it, or its label.
    pub(crate) fn display_name(&self, label: &str) -> String {
        if let Some(name) = self.display_names.borrow().get(label) {
            return name.clone().unwrap_or_else(|| label.to_string());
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
        saved.unwrap_or_else(|| label.to_string())
    }

    /// The edit dialog's Save (Settings → Displays): the display's name
    /// and its screen, as typed and chosen there.
    pub fn save_display_edit(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let displays = ui.global::<ui::Displays>();
        let label = displays.get_edit_label().to_string();
        if label.is_empty() {
            return;
        }
        displays.set_edit_label("".into());
        let screen = displays.get_edit_screen().max(0) as usize;
        self.apply_display_rename(&label, &displays.get_edit_name());
        self.set_display_screen(&label, screen);
    }

    /// Display `label`'s new name (its label again for no name), shown
    /// everywhere displays are.
    fn apply_display_rename(&mut self, label: &str, name: &str) {
        let name = name.trim();
        let kept = (!name.is_empty() && name != label).then(|| name.to_string());
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(
                &format!("{SETTING_PREFIX}{label}"),
                kept.as_deref().unwrap_or_default(),
            )
        {
            crate::controller::window::show_error(
                "Couldn't rename the display",
                &error.to_string(),
            );
            return;
        }
        self.display_names
            .borrow_mut()
            .insert(label.to_string(), kept);
        self.show_displays();
        self.show_macro_canvas();
        self.show_live_section();
    }
}
