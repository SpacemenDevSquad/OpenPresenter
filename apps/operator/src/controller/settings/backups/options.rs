//! What Settings → Library → Backups shows, and changing it.

use super::{FOLDER_SETTING, KEEP_SETTING, SCHEDULE_SETTING, SCHEDULES, Schedule, clamp_keep};
use crate::controller::Controller;
use crate::controller::window::show_error;
use crate::ui;
use chrono::NaiveDateTime;
use database::Backup;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::PathBuf;

impl Controller {
    /// Shows Settings → Library → Backups.
    pub fn show_backup_settings(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let settings = ui.global::<ui::BackupSettings>();
        let names: Vec<SharedString> = SCHEDULES
            .iter()
            .map(|(_, name, _)| (*name).into())
            .collect();
        settings.set_schedules(ModelRc::new(VecModel::from(names)));
        settings.set_schedule(self.schedule_index() as i32);
        settings.set_keep(self.backups_kept().to_string().into());
        if let Ok((folder, default)) = self.backup_folder() {
            settings.set_folder(folder.display().to_string().into());
            settings.set_in_default_folder(default);
        }
        self.show_backup_status();
    }

    /// Shows when the last backup was made, or why it failed. The folder is
    /// read on a thread: its drive may be slow.
    pub(super) fn show_backup_status(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let settings = ui.global::<ui::BackupSettings>();
        settings.set_running(self.backups.running);
        settings.set_failed(self.backups.problem.is_some() && !self.backups.running);
        if self.backups.running {
            settings.set_status("Backing up…".into());
            return;
        }
        if let Some(problem) = &self.backups.problem {
            settings.set_status(format!("Couldn't back up: {problem}").into());
            return;
        }
        let Ok((folder, _)) = self.backup_folder() else {
            return;
        };
        let unchanged = self.backups.unchanged;
        let ui = ui.as_weak();
        list_backups(folder, move |backups| {
            if let Some(ui) = ui.upgrade() {
                // Another may have started since.
                if ui.global::<ui::BackupSettings>().get_running() {
                    return;
                }
                let newest = backups.first().map(|newest| newest.made);
                ui.global::<ui::BackupSettings>()
                    .set_status(last_backup(newest, unchanged).into());
            }
        });
    }

    /// When to back up was chosen: its place in the list.
    pub fn set_backup_schedule(&mut self, index: usize) {
        let Some((name, _, schedule)) = SCHEDULES.get(index) else {
            return;
        };
        self.save_setting(SCHEDULE_SETTING, name);
        self.backups.timer.stop();
        self.backups.problem = None;
        if let Schedule::Every(interval) = schedule {
            self.back_up(Some(*interval));
        }
        self.show_backup_settings();
    }

    /// How many to keep was typed. Something that isn't a number puts the
    /// old value back.
    pub fn set_backups_kept(&mut self, text: &str) {
        if let Ok(keep) = text.trim().parse::<usize>() {
            self.save_setting(KEEP_SETTING, &clamp_keep(keep).to_string());
        }
        self.show_backup_settings();
    }

    /// That field's arrows.
    pub fn step_backups_kept(&mut self, step: i32) {
        let keep = self.backups_kept().saturating_add_signed(step as isize);
        self.set_backups_kept(&keep.to_string());
    }

    /// Settings → Library → Backups → Choose Folder…. Backups already made
    /// stay where they are.
    pub fn choose_backup_folder(&mut self) {
        let mut dialog = dialogs::FileDialog::new().set_title("Choose the backups' folder");
        if let Ok((folder, _)) = self.backup_folder()
            && let Some(folder) = folder.ancestors().find(|folder| folder.is_dir())
        {
            dialog = dialog.set_directory(folder);
        }
        let Some(picked) = dialog.pick_folder() else {
            return;
        };
        let folder = database::backup_folder_in(&picked);
        // A move or a tidy-up of the library would delete them.
        if database::media_folder().is_ok_and(|media| folder.starts_with(media)) {
            return show_error("Couldn't use this folder", "It is inside the library.");
        }
        match folder.to_str() {
            Some(text) => self.use_backup_folder(text),
            None => show_error("Couldn't use this folder", "Its name can't be saved."),
        }
    }

    /// Back to the default folder.
    pub fn reset_backup_folder(&mut self) {
        self.use_backup_folder("");
    }

    fn use_backup_folder(&mut self, folder: &str) {
        self.save_setting(FOLDER_SETTING, folder);
        self.backups.problem = None;
        if let Schedule::Every(interval) = self.schedule() {
            self.back_up(Some(interval));
        }
        self.show_backup_settings();
    }
}

/// Reads the backup folder on a thread, and hands its backups to `show` on
/// the window's.
pub(super) fn list_backups(folder: PathBuf, show: impl FnOnce(Vec<Backup>) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("list-backups".into())
        .spawn(move || {
            let backups = database::backups_in(&folder);
            let _ = slint::invoke_from_event_loop(move || show(backups));
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "couldn't list the backups");
    }
}

/// When the newest backup was made. `unchanged`: another was wanted, but
/// there was nothing new to save.
pub(super) fn last_backup(newest: Option<NaiveDateTime>, unchanged: bool) -> String {
    match newest.map(shown_date) {
        Some(date) if unchanged => format!("No changes since the last backup: {date}"),
        Some(date) => format!("Last backup: {date}"),
        None => "No backups yet".into(),
    }
}

/// "December 17, 2026, 2:30 PM"
pub(super) fn shown_date(made: NaiveDateTime) -> String {
    made.format("%B %-d, %Y, %-I:%M %p").to_string()
}
