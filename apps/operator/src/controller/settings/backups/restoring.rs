//! Choosing a backup to restore.

use super::options::{list_backups, shown_date};
use crate::controller::Controller;
use crate::ui;
use database::{Backup, LibraryChange};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

impl Controller {
    /// Restore Backup…: lists them, newest first.
    pub fn open_restore_dialog(&mut self) {
        let Ok((folder, _)) = self.backup_folder() else {
            return;
        };
        list_backups(folder, |backups| {
            crate::controller::with_controller(|c| c.show_restore_dialog(backups));
        });
    }

    fn show_restore_dialog(&mut self, backups: Vec<Backup>) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let names: Vec<SharedString> = backups
            .iter()
            .map(|backup| shown_date(backup.made).into())
            .collect();
        self.backups.listed = backups;
        let dialog = ui.global::<ui::RestoreDialog>();
        dialog.set_names(ModelRc::new(VecModel::from(names)));
        dialog.set_choice(0);
        dialog.set_open(true);
    }

    /// The Restore pop-up's answer: the chosen backup, or -1 for Cancel.
    pub fn restore_answer(&mut self, choice: i32) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::RestoreDialog>().set_open(false);
        }
        let listed = std::mem::take(&mut self.backups.listed);
        let chosen = usize::try_from(choice)
            .ok()
            .and_then(|choice| listed.into_iter().nth(choice));
        if let Some(backup) = chosen {
            self.change_library(LibraryChange::Restore(backup.file), "Restoring the backup");
        }
    }
}
