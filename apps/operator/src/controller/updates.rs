//! Updates (ADR-0092, ADR-0094): Settings → Configuration → Updates (the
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
//! Nothing is fetched unless checking is on or Check Now is clicked.

use super::Controller;
use ::updates::install::Prepared;
use ::updates::{Check, Download, UpdateError};

/// "true" when OpenPresenter may check for updates on its own.
const CHECK_SETTING: &str = "updates.check";
/// "true" when updates found are installed on their own, at quit.
const AUTO_INSTALL_SETTING: &str = "updates.auto_install";
/// When the last check on its own ran (seconds since 1970), so it runs at
/// most once a day.
const LAST_CHECK_SETTING: &str = "updates.last_check";
/// The version that last ran, to tell the user after an update.
const LAST_VERSION_SETTING: &str = "updates.last_version";
/// The version being installed, and its release notes page, for the
/// "updated" notice.
const INSTALLING_VERSION_SETTING: &str = "updates.installing_version";
const INSTALLING_NOTES_SETTING: &str = "updates.installing_notes";
/// How often a check runs on its own.
const CHECK_EVERY_SECONDS: u64 = 24 * 60 * 60;
/// How long after startup a check on its own waits, so startup stays quick.
pub(crate) const DELAY_AFTER_START: std::time::Duration = std::time::Duration::from_secs(60);

/// What the update pop-up shows (`update-dialog-mode`).
const DIALOG_FOUND: i32 = 0;
const DIALOG_WORKING: i32 = 1;
const DIALOG_UPDATED: i32 = 2;
const DIALOG_FAILED: i32 = 3;

/// The update pop-up's buttons (`update-dialog-answer`); anything else
/// closes it (Ignore, OK).
const ANSWER_UPDATE_NOW: i32 = 0;
const ANSWER_NOTES: i32 = 1;

/// An update a check found.
#[derive(Debug, Clone)]
struct Found {
    version: String,
    notes: String,
    download: Option<Download>,
}

/// This session's updates.
#[derive(Debug, Default)]
pub(crate) struct UpdateState {
    /// What the last check found.
    found: Option<Found>,
    /// A version the user chose Ignore for: no more pop-ups for it, except
    /// after Check Now.
    ignored: Option<String>,
    /// Downloading and unpacking (one at a time).
    busy: bool,
    /// An update unpacked and ready, installed when OpenPresenter quits.
    ready: Option<(String, Prepared)>,
    /// Start the new version once it is installed (Update Now).
    restart: bool,
    /// The release notes page the pop-up's Release Notes opens.
    dialog_notes: String,
}

impl Controller {
    fn setting_on(&self, key: &str) -> bool {
        self.database()
            .and_then(|database| database.setting(key).ok().flatten())
            .is_some_and(|value| value == "true")
    }

    /// Shows the Updates section's switches and this version.
    pub fn show_update_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_check_updates(self.setting_on(CHECK_SETTING));
            ui.set_auto_install_updates(self.setting_on(AUTO_INSTALL_SETTING));
            if ui.get_update_status().is_empty() {
                ui.set_update_status(format!("This is OpenPresenter {}.", crate::VERSION).into());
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
        if ui.get_update_checking() || self.update_state.busy {
            return;
        }
        ui.set_update_checking(true);
        ui.set_update_status("Checking…".into());
        ui.set_update_notes("".into());
        let spawned = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let found = ::updates::check(crate::VERSION);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|controller| controller.update_checked(found, asked));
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
        ui.set_update_checking(false);
        let (version, notes, download) = match found {
            Ok(Check::UpToDate) => {
                ui.set_update_status(
                    format!("OpenPresenter {} is up to date.", crate::VERSION).into(),
                );
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't check for updates");
                ui.set_update_status(format!("Couldn't check: {error}.").into());
                return;
            }
            Ok(Check::Available {
                version,
                notes,
                download,
            }) => (version, notes, download),
        };
        tracing::info!(%version, "a newer version is available");
        ui.set_update_notes(notes.clone().into());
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
            ui.set_update_status(
                format!("OpenPresenter {version} will be installed when you quit.").into(),
            );
            return;
        }
        ui.set_update_status(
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
                    crate::VERSION
                )
            } else {
                format!(
                    "OpenPresenter {version} is available, but not yet for this computer. You \
                     have {}.",
                    crate::VERSION
                )
            };
            self.show_update_dialog(DIALOG_FOUND, "Update Found", &text, &notes);
            ui.set_update_dialog_can_install(download.is_some());
        }
    }

    fn show_update_dialog(&mut self, mode: i32, title: &str, text: &str, notes: &str) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.update_state.dialog_notes = notes.to_string();
        ui.set_update_dialog_mode(mode);
        ui.set_update_dialog_title(title.into());
        ui.set_update_dialog_text(text.into());
        ui.set_update_dialog_has_notes(!notes.is_empty());
        ui.set_update_dialog_open(true);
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
                    DIALOG_WORKING,
                    "Updating OpenPresenter",
                    &format!("Downloading OpenPresenter {}…", found.version),
                    "",
                );
                self.start_update(found.version, found.notes, download, true);
            }
            ANSWER_NOTES => {
                let notes = self.update_state.dialog_notes.clone();
                if !notes.is_empty() {
                    self.open_web_link(&notes);
                }
            }
            _ => {
                if ui.get_update_dialog_mode() == DIALOG_FOUND
                    && let Some(found) = &self.update_state.found
                {
                    self.update_state.ignored = Some(found.version.clone());
                }
                ui.set_update_dialog_open(false);
            }
        }
    }

    /// Downloads and unpacks an update on a thread of its own; `now` (Update
    /// Now) then quits, installs and reopens, otherwise it waits for quit.
    fn start_update(&mut self, version: String, notes: String, download: Download, now: bool) {
        if self.update_state.busy {
            return;
        }
        let Some(folder) = ::updates::download_folder() else {
            self.update_failed("the folder for downloads isn't known".into(), now);
            return;
        };
        self.update_state.busy = true;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_update_status(format!("Downloading OpenPresenter {version}…").into());
        }
        let spawned = std::thread::Builder::new()
            .name("update-download".into())
            .spawn(move || {
                let mut shown = 0;
                let shown_version = version.clone();
                let result = ::updates::download(&download, &folder, |so_far, total| {
                    let percent = so_far * 100 / total.max(1);
                    if percent >= shown + 5 {
                        shown = percent;
                        let version = shown_version.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            crate::with_controller(|c| c.update_progress(&version, percent, now));
                        });
                    }
                })
                .and_then(|path| ::updates::install::prepare(&path));
                let _ = slint::invoke_from_event_loop(move || {
                    crate::with_controller(|c| c.update_prepared(result, version, notes, now));
                });
            });
        if let Err(error) = spawned {
            self.update_state.busy = false;
            self.update_failed(error.to_string(), now);
        }
    }

    fn update_progress(&mut self, version: &str, percent: u64, now: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let text = format!("Downloading OpenPresenter {version}… {percent}%");
        if now {
            ui.set_update_dialog_text(text.clone().into());
        }
        ui.set_update_status(text.into());
    }

    fn update_prepared(
        &mut self,
        result: Result<Prepared, UpdateError>,
        version: String,
        notes: String,
        now: bool,
    ) {
        self.update_state.busy = false;
        let prepared = match result {
            Ok(prepared) => prepared,
            Err(error) => {
                tracing::warn!(%error, %version, "couldn't download the update");
                self.update_failed(error.to_string(), now);
                return;
            }
        };
        tracing::info!(%version, "an update is ready to install");
        self.save_setting(INSTALLING_VERSION_SETTING, &version);
        self.save_setting(INSTALLING_NOTES_SETTING, &notes);
        self.update_state.ready = Some((version.clone(), prepared));
        if let Some(ui) = self.ui.upgrade() {
            ui.set_update_status(
                format!("OpenPresenter {version} will be installed when you quit.").into(),
            );
        }
        if now {
            self.update_ready_now();
        }
    }

    /// Update Now with the update ready: quit (asking about unsaved work as
    /// any quit does), install, reopen.
    fn update_ready_now(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_update_dialog_text("Installing… OpenPresenter will reopen.".into());
        }
        self.update_state.restart = true;
        if self.quit() {
            let _ = slint::quit_event_loop();
        } else {
            // Kept working: it installs at quit instead.
            self.update_state.restart = false;
            if let Some(ui) = self.ui.upgrade() {
                ui.set_update_dialog_open(false);
            }
        }
    }

    fn update_failed(&mut self, error: String, now: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_update_status(format!("Couldn't update: {error}.").into());
        }
        if now {
            self.show_update_dialog(
                DIALOG_FAILED,
                "Couldn't update",
                &format!("{error}. You can download it from openpresenter.org instead."),
                "",
            );
        }
    }

    /// As OpenPresenter quits: hands a ready update to the installer, which
    /// waits for it to end.
    pub fn install_waiting_update(&mut self) {
        let Some((version, prepared)) = self.update_state.ready.take() else {
            return;
        };
        let restart = self.update_state.restart;
        match ::updates::install::install_after_exit(&prepared, restart) {
            Ok(()) => tracing::info!(%version, restart, "installing the update after quitting"),
            Err(error) => tracing::error!(%error, %version, "couldn't start installing the update"),
        }
    }

    /// At startup: says so if OpenPresenter was updated since it last ran,
    /// and clears the downloaded update.
    pub fn notice_update_installed(&mut self) {
        let previous = self
            .database()
            .and_then(|database| database.setting(LAST_VERSION_SETTING).ok().flatten());
        self.save_setting(LAST_VERSION_SETTING, crate::VERSION);
        let Some(previous) = previous else {
            return;
        };
        if !::updates::is_newer(crate::VERSION, &previous) {
            return;
        }
        tracing::info!(from = %previous, to = %crate::VERSION, "OpenPresenter was updated");
        if let Some(folder) = ::updates::download_folder() {
            let _ = std::fs::remove_dir_all(folder);
        }
        let installing = self
            .database()
            .and_then(|database| database.setting(INSTALLING_VERSION_SETTING).ok().flatten());
        let notes = if installing.as_deref() == Some(crate::VERSION) {
            self.database()
                .and_then(|database| database.setting(INSTALLING_NOTES_SETTING).ok().flatten())
                .unwrap_or_default()
        } else {
            String::new()
        };
        self.show_update_dialog(
            DIALOG_UPDATED,
            "OpenPresenter Updated",
            &format!("OpenPresenter has been updated to {}.", crate::VERSION),
            &notes,
        );
    }
}

fn seconds_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
