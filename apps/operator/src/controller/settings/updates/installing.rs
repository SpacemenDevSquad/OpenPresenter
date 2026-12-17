//! Downloading and installing an update.

use crate::controller::Controller;
use crate::controller::settings::updates::LAST_VERSION_SETTING;
use crate::controller::settings::updates::state::{DIALOG_FAILED, DIALOG_UPDATED};
use crate::ui;
use ::updates::install::Prepared;
use slint::ComponentHandle;
use updates::{Download, UpdateError};

/// The version being installed, and its release notes page, for the
/// "updated" notice.
const INSTALLING_VERSION_SETTING: &str = "updates.installing_version";

const INSTALLING_NOTES_SETTING: &str = "updates.installing_notes";

impl Controller {
    /// Downloads and unpacks an update on a thread of its own; `now` (Update
    /// Now) then quits, installs and reopens, otherwise it waits for quit.
    pub(crate) fn start_update(
        &mut self,
        version: String,
        notes: String,
        download: Download,
        now: bool,
    ) {
        if self.update_state.busy {
            return;
        }
        let Some(folder) = ::updates::download_folder() else {
            self.update_failed("the folder for downloads isn't known".into(), now);
            return;
        };
        self.update_state.busy = true;
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::UpdateSettings>()
                .set_status(format!("Downloading OpenPresenter {version}…").into());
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
                            crate::controller::with_controller(|c| {
                                c.update_progress(&version, percent, now)
                            });
                        });
                    }
                })
                .and_then(|path| ::updates::install::prepare(&path));
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|c| {
                        c.update_prepared(result, version, notes, now)
                    });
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
            ui.global::<ui::UpdateDialog>()
                .set_text(text.clone().into());
        }
        ui.global::<ui::UpdateSettings>().set_status(text.into());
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
            ui.global::<ui::UpdateSettings>().set_status(
                format!("OpenPresenter {version} will be installed when you quit.").into(),
            );
        }
        if now {
            self.update_ready_now();
        }
    }

    /// Update Now with the update ready: quit (asking about unsaved work as
    /// any quit does), install, reopen.
    pub(crate) fn update_ready_now(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::UpdateDialog>()
                .set_text("Installing… OpenPresenter will reopen.".into());
        }
        self.update_state.restart = true;
        if self.quit() {
            let _ = slint::quit_event_loop();
        } else {
            // Kept working: it installs at quit instead.
            self.update_state.restart = false;
            if let Some(ui) = self.ui.upgrade() {
                ui.global::<ui::UpdateDialog>().set_open(false);
            }
        }
    }

    fn update_failed(&mut self, error: String, now: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::UpdateSettings>()
                .set_status(format!("Couldn't update: {error}.").into());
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
        self.save_setting(LAST_VERSION_SETTING, crate::cli::VERSION);
        let Some(previous) = previous else {
            return;
        };
        if !::updates::is_newer(crate::cli::VERSION, &previous) {
            return;
        }
        tracing::info!(from = %previous, to = %crate::cli::VERSION, "OpenPresenter was updated");
        if let Some(folder) = ::updates::download_folder() {
            let _ = std::fs::remove_dir_all(folder);
        }
        let installing = self
            .database()
            .and_then(|database| database.setting(INSTALLING_VERSION_SETTING).ok().flatten());
        let notes = if installing.as_deref() == Some(crate::cli::VERSION) {
            self.database()
                .and_then(|database| database.setting(INSTALLING_NOTES_SETTING).ok().flatten())
                .unwrap_or_default()
        } else {
            String::new()
        };
        self.show_update_dialog(
            DIALOG_UPDATED,
            "OpenPresenter Updated",
            &format!("OpenPresenter has been updated to {}.", crate::cli::VERSION),
            &notes,
        );
    }
}
