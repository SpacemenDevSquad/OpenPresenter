//! Settings → Updates.

use crate::controller::Controller;
use crate::ui;
use slint::ComponentHandle;

/// "true" when OpenPresenter may check for updates on its own.
pub(crate) const CHECK_SETTING: &str = "updates.check";

/// "true" when updates found are installed on their own, at quit.
pub(crate) const AUTO_INSTALL_SETTING: &str = "updates.auto_install";

impl Controller {
    pub(crate) fn setting_on(&self, key: &str) -> bool {
        self.database()
            .and_then(|database| database.setting(key).ok().flatten())
            .is_some_and(|value| value == "true")
    }

    /// Shows the Updates section's switches and this version.
    pub fn show_update_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let update_settings = ui.global::<ui::UpdateSettings>();
            update_settings.set_automatic(self.setting_on(CHECK_SETTING));
            update_settings.set_auto_install(self.setting_on(AUTO_INSTALL_SETTING));
            if update_settings.get_status().is_empty() {
                update_settings
                    .set_status(format!("This is OpenPresenter {}.", crate::cli::VERSION).into());
            }
        }
    }

    /// The "Check for updates" switch.
    pub fn set_check_updates(&mut self, on: bool) {
        self.save_setting(CHECK_SETTING, if on { "true" } else { "false" });
        self.show_update_settings();
    }

    /// The "Automatically install updates" switch. Turned on with an update
    /// already found, it is fetched now.
    pub fn set_auto_install_updates(&mut self, on: bool) {
        self.save_setting(AUTO_INSTALL_SETTING, if on { "true" } else { "false" });
        self.show_update_settings();
        if on
            && let Some(found) = self.update_state.found.clone()
            && let Some(download) = found.download
            && self.update_state.ready.is_none()
        {
            self.start_update(found.version, found.notes, download, false);
        }
    }
}
