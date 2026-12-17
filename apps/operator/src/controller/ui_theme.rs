//! Settings → UI Theme: the colors of the operator's windows (`Theme` in
//! `ui/theme.slint`), kept between runs.

use super::Controller;
use crate::ui::Theme;
use slint::ComponentHandle;

const SETTING: &str = "ui.theme";

/// What the setting holds, in the order of the choices; the first is the
/// default.
const THEMES: [&str; 3] = ["violet", "dark", "orange"];

impl Controller {
    /// Gives the window the theme of last time.
    pub(super) fn restore_ui_theme(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let saved = database.setting(SETTING).ok().flatten();
        if let Some(choice) = saved.and_then(|saved| place_of(&saved)) {
            ui.global::<Theme>().set_choice(choice);
        }
    }

    /// Another theme was chosen (the window already shows it).
    pub fn ui_theme_changed(&self) {
        let choice = self.ui_theme();
        if let Some(playback) = &self.playback {
            playback.window.global::<Theme>().set_choice(choice);
        }
        let name = usize::try_from(choice)
            .ok()
            .and_then(|place| THEMES.get(place));
        if let (Some(name), Some(database)) = (name, self.database())
            && let Err(error) = database.set_setting(SETTING, name)
        {
            tracing::warn!(%error, "couldn't save the UI theme");
        }
    }

    /// The theme shown, for other windows to follow.
    pub(super) fn ui_theme(&self) -> i32 {
        self.ui
            .upgrade()
            .map_or(0, |ui| ui.global::<Theme>().get_choice())
    }
}

/// Where a saved theme is among the choices.
fn place_of(saved: &str) -> Option<i32> {
    let place = THEMES.iter().position(|theme| *theme == saved)?;
    i32::try_from(place).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_themes_are_found_and_unknown_ones_ignored() {
        assert_eq!(place_of("violet"), Some(0));
        assert_eq!(place_of("dark"), Some(1));
        assert_eq!(place_of("orange"), Some(2));
        assert_eq!(place_of("mauve"), None);
    }
}
