//! Settings → UI Theme: the colors of the operator's windows (`Theme` in
//! `ui/theme/theme.slint`), kept between runs.

use crate::controller::Controller;
use crate::ui::Theme;
use slint::ComponentHandle;

const SETTING: &str = "ui.theme";

/// What the setting holds, in the order of the choices; the first is the
/// default.
const THEMES: [&str; 3] = ["violet", "dark", "orange"];

impl Controller {
    /// Gives the window the theme of last time.
    pub(crate) fn restore_ui_theme(&self) {
        let (Some(ui), Some(database)) = (self.ui.upgrade(), self.database()) else {
            return;
        };
        let saved = database.setting(SETTING).ok().flatten();
        if let Some(choice) = saved.and_then(|saved| place_of(&saved)) {
            ui.global::<Theme>().set_choice(choice);
        }
        #[cfg(target_os = "windows")]
        crate::messages::look::follow_theme(&ui);
    }

    /// Another theme was chosen (the window already shows it).
    pub fn ui_theme_changed(&self) {
        let choice = self.ui_theme();
        #[cfg(target_os = "windows")]
        if let Some(ui) = self.ui.upgrade() {
            crate::messages::look::follow_theme(&ui);
        }
        if let Some(playback) = &self.playback {
            playback.window.global::<Theme>().set_choice(choice);
        }
        // Open pop-out previews and remotes follow.
        self.send_preview_look();
        self.send_theme_to_remotes();
        let name = usize::try_from(choice)
            .ok()
            .and_then(|place| THEMES.get(place));
        if let (Some(name), Some(database)) = (name, self.database())
            && let Err(error) = database.set_setting(SETTING, name)
        {
            tracing::warn!(%error, "couldn't save the UI theme");
        }
    }

    /// The theme shown, by the name the setting keeps ("violet"…), for
    /// remotes to follow.
    pub(crate) fn ui_theme_name(&self) -> &'static str {
        usize::try_from(self.ui_theme())
            .ok()
            .and_then(|place| THEMES.get(place))
            .copied()
            .unwrap_or(THEMES[0])
    }

    /// The theme shown, for other windows to follow.
    pub(crate) fn ui_theme(&self) -> i32 {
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
#[path = "../../../tests/unit/controller/settings/ui_theme.rs"]
mod tests;
