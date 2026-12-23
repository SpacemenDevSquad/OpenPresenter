//! Updates (ADR-0018): Settings → Configuration → Updates (the
//! "Check for updates" and "Automatically install updates" switches, Check
//! Now, what the last check found), the Update Found pop-up, downloading
//! and installing. The `updates` crate does the asking, the signature
//! checks and the installing; this decides when, and shows it.
//!
//! - With **Automatically install updates** on, an update found is
//!   downloaded quietly and installed when OpenPresenter quits; the next
//!   start says it was updated.
//! - Otherwise **Update Found** offers Update Now (download, quit, install,
//!   reopen), Release Notes, and Ignore (no more pop-ups for it this
//!   session, unless the user clicks Check Now).
//!
//! Pre-releases are looked for only with **Include pre-releases** on (off
//! by default).
//!
//! Nothing is fetched unless checking is on or Check Now is clicked.

pub(crate) mod installing;
pub(crate) mod settings;
pub(crate) mod state;

use crate::controller::Controller;
use crate::controller::settings::updates::settings::{
    AUTO_INSTALL_SETTING, CHECK_SETTING, PRE_RELEASES_SETTING,
};
use crate::controller::settings::updates::state::{
    ANSWER_CANCEL, ANSWER_NOTES, ANSWER_UPDATE_NOW, DIALOG_DOWNLOADING, DIALOG_FOUND, Found,
};
use crate::ui;
use slint::ComponentHandle;
use updates::{Check, UpdateError};

/// When the last check on its own ran (seconds since 1970), so it runs at
/// most once a day.
const LAST_CHECK_SETTING: &str = "updates.last_check";

/// The version that last ran, to tell the user after an update.
const LAST_VERSION_SETTING: &str = "updates.last_version";

/// How often a check runs on its own.
const CHECK_EVERY_SECONDS: u64 = 24 * 60 * 60;

/// How long after startup a check on its own waits, so startup stays quick.
pub(crate) const DELAY_AFTER_START: std::time::Duration = std::time::Duration::from_secs(60);

impl Controller {
    /// A minute after startup: checks, if the switch is on and the last
    /// check was a day or more ago.
    pub fn check_for_updates_if_due(&mut self) {
        if !self.setting_on(CHECK_SETTING) {
            return;
        }
        let now = seconds_now();
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_CHECK_SETTING).ok().flatten())
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        if now.saturating_sub(last) < CHECK_EVERY_SECONDS {
            return;
        }
        self.save_setting(LAST_CHECK_SETTING, &now.to_string());
        self.check_for_updates(false);
    }

    /// Asks openpresenter.org on a thread of its own. `asked` is true for
    /// Check Now, which shows the pop-up even for an ignored version.
    pub fn check_for_updates(&mut self, asked: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let update_settings = ui.global::<ui::UpdateSettings>();
        if update_settings.get_checking() || self.update_state.busy {
            return;
        }
        update_settings.set_checking(true);
        update_settings.set_status("Checking…".into());
        update_settings.set_notes("".into());
        let pre_releases = self.setting_on(PRE_RELEASES_SETTING);
        let spawned = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let found = ::updates::check(crate::cli::VERSION, pre_releases);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.update_checked(found, asked)
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't start the update check");
            self.update_checked(Err(UpdateError::Network(error.to_string())), asked);
        }
    }

    /// Shows what a check found, and acts on it.
    fn update_checked(&mut self, found: Result<Check, UpdateError>, asked: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let update_settings = ui.global::<ui::UpdateSettings>();
        update_settings.set_checking(false);
        // The switch may have been turned off while the check ran.
        let unwanted = |version: &str| {
            ::updates::is_pre_release(version) && !self.setting_on(PRE_RELEASES_SETTING)
        };
        let found = match found {
            Ok(Check::Available { version, .. }) if unwanted(&version) => Ok(Check::UpToDate),
            found => found,
        };
        let (version, notes, download) = match found {
            Ok(Check::UpToDate) => {
                update_settings.set_status(
                    format!("OpenPresenter {} is up to date.", crate::cli::VERSION).into(),
                );
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't check for updates");
                update_settings.set_status(check_failed(&error).into());
                return;
            }
            Ok(Check::Available {
                version,
                notes,
                download,
            }) => (version, notes, download),
        };
        tracing::info!(%version, "a newer version is available");
        update_settings.set_notes(notes.clone().into());
        self.update_state.found = Some(Found {
            version: version.clone(),
            notes: notes.clone(),
            download: download.clone(),
        });
        if self
            .update_state
            .ready
            .as_ref()
            .is_some_and(|(ready, _)| *ready == version)
        {
            update_settings.set_status(
                format!("OpenPresenter {version} will be installed when you quit.").into(),
            );
            return;
        }
        update_settings.set_status(
            if download.is_some() {
                format!("OpenPresenter {version} is available.")
            } else {
                format!("OpenPresenter {version} is available, but not yet for this computer.")
            }
            .into(),
        );
        if let Some(download) = download.clone()
            && self.setting_on(AUTO_INSTALL_SETTING)
        {
            self.start_update(version, notes, download, false);
            return;
        }
        if asked || self.update_state.ignored.as_deref() != Some(version.as_str()) {
            let text = if download.is_some() {
                format!(
                    "OpenPresenter {version} is available. You have {}.",
                    crate::cli::VERSION
                )
            } else {
                format!(
                    "OpenPresenter {version} is available, but not yet for this computer. You \
                     have {}.",
                    crate::cli::VERSION
                )
            };
            self.show_update_dialog(DIALOG_FOUND, "Update Found", &text, &notes);
            ui.global::<ui::UpdateDialog>()
                .set_can_install(download.is_some());
        }
    }

    fn show_update_dialog(&mut self, mode: i32, title: &str, text: &str, notes: &str) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.update_state.dialog_notes = notes.to_string();
        let update_dialog = ui.global::<ui::UpdateDialog>();
        update_dialog.set_mode(mode);
        update_dialog.set_progress(0.0);
        update_dialog.set_title(title.into());
        update_dialog.set_text(text.into());
        update_dialog.set_has_notes(!notes.is_empty());
        update_dialog.set_open(true);
    }

    /// The update pop-up's buttons.
    pub fn update_dialog_answer(&mut self, answer: i32) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        match answer {
            ANSWER_UPDATE_NOW => {
                let Some(found) = self.update_state.found.clone() else {
                    return;
                };
                let Some(download) = found.download.clone() else {
                    return;
                };
                if self
                    .update_state
                    .ready
                    .as_ref()
                    .is_some_and(|(ready, _)| *ready == found.version)
                {
                    // Downloaded already, in the background: install now.
                    self.update_ready_now();
                    return;
                }
                self.show_update_dialog(
                    DIALOG_DOWNLOADING,
                    "Updating OpenPresenter",
                    &format!("Downloading OpenPresenter {}…", found.version),
                    "",
                );
                self.start_update(found.version, found.notes, download, true);
            }
            ANSWER_CANCEL => self.cancel_update(),
            ANSWER_NOTES => {
                let notes = self.update_state.dialog_notes.clone();
                if !notes.is_empty() {
                    self.open_web_link(&notes);
                }
            }
            _ => {
                let update_dialog = ui.global::<ui::UpdateDialog>();
                if update_dialog.get_mode() == DIALOG_FOUND
                    && let Some(found) = &self.update_state.found
                {
                    self.update_state.ignored = Some(found.version.clone());
                }
                update_dialog.set_open(false);
            }
        }
    }
}

fn seconds_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// What Settings says when a check failed: the server not answering in
/// plain words (the network's own error is only logged), anything else
/// as it is.
pub(crate) fn check_failed(error: &UpdateError) -> String {
    match error {
        UpdateError::Network(_) => "Couldn't contact OpenPresenter server.".to_string(),
        other => format!("Couldn't check: {other}."),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/settings/updates/mod.rs"]
mod tests;
