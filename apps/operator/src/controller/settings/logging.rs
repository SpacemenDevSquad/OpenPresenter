//! Settings → Configuration → Developer (ADR-0016): how much the logs folder
//! holds, opening and purging it, the "Detailed logs" switch, and the
//! notice after a crash. The log files themselves are the `logs` crate's.

use crate::controller::Controller;
use crate::ui;
use slint::ComponentHandle;

/// "true" when the programs should log in detail (like `--debug`), read at
/// startup.
pub(crate) const DETAILED_SETTING: &str = "logging.detailed";
/// The newest crash file a notice was shown for.
const CRASH_SEEN_SETTING: &str = "logging.crash_seen";

/// Whether "Detailed logs" is on, read before the window opens (and before
/// logging starts, so it can't log a problem).
pub(crate) fn detailed_chosen() -> bool {
    database::library_path()
        .and_then(|path| database::Database::open(&path))
        .ok()
        .and_then(|database| database.setting(DETAILED_SETTING).ok().flatten())
        .is_some_and(|value| value == "true")
}

impl Controller {
    /// Shows the Developer section's values: the switch, and how much the
    /// logs take.
    pub fn show_logging_settings(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let detailed = self
                .database()
                .and_then(|database| database.setting(DETAILED_SETTING).ok().flatten())
                .is_some_and(|value| value == "true");
            let developer_settings = ui.global::<ui::DeveloperSettings>();
            developer_settings.set_detailed_logs(detailed);
            developer_settings.set_logs_size(
                crate::controller::media::videos::settings::format_size(logs::size()).into(),
            );
        }
    }

    /// The "Detailed logs" switch: used from the next start.
    pub fn set_detailed_logs(&mut self, on: bool) {
        let saved = self.database().map(|database| {
            database.set_setting(DETAILED_SETTING, if on { "true" } else { "false" })
        });
        if let Some(Err(error)) = saved {
            tracing::warn!(%error, "couldn't save the detailed logs setting");
        }
        self.show_logging_settings();
    }

    /// Settings → Developer → Open Logs Folder: shows it in Finder (or the
    /// file manager).
    pub fn open_logs_folder(&mut self) {
        let opened = logs::folder()
            .ok_or_else(|| "the logs folder isn't known".to_string())
            .and_then(|folder| {
                std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
                crate::controller::files::powerpoint::open_link(&folder.to_string_lossy())
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = opened {
            crate::controller::window::show_error("Couldn't open the logs folder", &error);
        }
    }

    /// Settings → Developer → Purge Logs…: after asking, deletes the logs and
    /// crash files, except the logs being written now.
    pub fn purge_logs(&mut self) {
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Purge all logs?")
            .set_description("Every log and crash file is deleted, except this session's.")
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "Purge".into(),
                "Cancel".into(),
            ))
            .show();
        if !matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Purge") {
            return;
        }
        match logs::purge() {
            Ok(removed) => tracing::info!(files = removed, "purged the logs"),
            Err(error) => {
                crate::controller::window::show_error("Couldn't purge the logs", &error.to_string())
            }
        }
        self.show_logging_settings();
    }

    /// At startup: if a program crashed since the last notice, says so and
    /// offers the logs folder. Nothing is ever sent anywhere.
    pub fn notice_crashes(&mut self) {
        let seen = self
            .database()
            .and_then(|database| database.setting(CRASH_SEEN_SETTING).ok().flatten());
        let crashes = logs::crashes_since(seen.as_deref());
        let Some(newest) = crashes.last() else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(CRASH_SEEN_SETTING, newest)
        {
            tracing::warn!(%error, "couldn't note the crash notice as shown");
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title("OpenPresenter closed unexpectedly")
            .set_description("A crash log was saved on this computer.")
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "Open Logs Folder".into(),
                "OK".into(),
            ))
            .show();
        if matches!(answer, rfd::MessageDialogResult::Custom(choice) if choice == "Open Logs Folder")
        {
            self.open_logs_folder();
        }
    }
}
