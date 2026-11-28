//! Settings → Configuration → Updates (ADR-0092): the "Check for updates"
//! switch, Check Now, and what the last check found. Checks run on a
//! thread of their own; the `updates` crate does the asking and the
//! signature checks. Nothing is fetched unless the switch is on or Check
//! Now is clicked.

use super::Controller;

/// "true" when OpenPresenter may check for updates on its own.
const CHECK_SETTING: &str = "updates.check";
/// When the last check on its own ran (seconds since 1970), so it runs at
/// most once a day.
const LAST_CHECK_SETTING: &str = "updates.last_check";
/// How often a check runs on its own.
const CHECK_EVERY_SECONDS: u64 = 24 * 60 * 60;
/// How long after startup a check on its own waits, so startup stays quick.
pub(crate) const DELAY_AFTER_START: std::time::Duration = std::time::Duration::from_secs(60);

impl Controller {
    fn checks_on_their_own(&self) -> bool {
        self.database()
            .and_then(|database| database.setting(CHECK_SETTING).ok().flatten())
            .is_some_and(|value| value == "true")
    }

    /// Shows the Updates section's switch and this version.
    pub fn show_update_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_check_updates(self.checks_on_their_own());
            if ui.get_update_status().is_empty() {
                ui.set_update_status(
                    format!("This is OpenPresenter {}.", env!("CARGO_PKG_VERSION")).into(),
                );
            }
        }
    }

    /// The "Check for updates" switch.
    pub fn set_check_updates(&mut self, on: bool) {
        let saved = self
            .database()
            .map(|database| database.set_setting(CHECK_SETTING, if on { "true" } else { "false" }));
        if let Some(Err(error)) = saved {
            tracing::warn!(%error, "couldn't save the update check setting");
        }
        self.show_update_settings();
    }

    /// A minute after startup: checks, if the switch is on and the last
    /// check was a day or more ago.
    pub fn check_for_updates_if_due(&mut self) {
        if !self.checks_on_their_own() {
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
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(LAST_CHECK_SETTING, &now.to_string())
        {
            tracing::warn!(%error, "couldn't note the update check");
        }
        self.check_for_updates();
    }

    /// Settings → Updates → Check Now (and checks on their own): asks
    /// openpresenter.org on a thread of its own.
    pub fn check_for_updates(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        if ui.get_update_checking() {
            return;
        }
        ui.set_update_checking(true);
        ui.set_update_status("Checking…".into());
        ui.set_update_notes("".into());
        let spawned = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(|| {
                let found = updates::check(env!("CARGO_PKG_VERSION"));
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| controller.update_checked(found));
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't start the update check");
            self.update_checked(Err(updates::UpdateError::Network(error.to_string())));
        }
    }

    /// Shows what a check found.
    fn update_checked(&mut self, found: Result<updates::Check, updates::UpdateError>) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_update_checking(false);
        let (status, notes) = match found {
            Ok(updates::Check::UpToDate) => (
                format!("OpenPresenter {} is up to date.", env!("CARGO_PKG_VERSION")),
                String::new(),
            ),
            Ok(updates::Check::Available {
                version,
                notes,
                download,
            }) => {
                tracing::info!(%version, "a newer version is available");
                let status = if download.is_some() {
                    format!("OpenPresenter {version} is available.")
                } else {
                    format!("OpenPresenter {version} is available, but not yet for this computer.")
                };
                (status, notes)
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't check for updates");
                (format!("Couldn't check: {error}."), String::new())
            }
        };
        ui.set_update_status(status.into());
        ui.set_update_notes(notes.into());
    }
}

fn seconds_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
