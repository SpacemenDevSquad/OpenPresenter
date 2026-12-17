//! Settings → Library → Backups: when backups are made, where, and how many
//! are kept (ADR-0004). Off until turned on; Back Up Now always works.
//!
//! A backup is made on a thread of its own, so nothing waits for it. Only
//! the one made when quitting is waited for, behind the progress pop-up,
//! while the output keeps showing.

mod options;
mod restoring;

use crate::controller::Controller;
use crate::controller::library::changing::report_progress;
use crate::controller::window::show_error;
use chrono::NaiveDateTime;
use database::{Backup, DbError, Place};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::Duration;

/// How long after the window opens the first backup may start: not while
/// the output engine and the library are still getting ready.
pub(crate) const FIRST_BACKUP_DELAY: Duration = Duration::from_secs(5);

/// When a backup is due while a dialog is open, it is tried again this much
/// later.
const RETRY_DELAY: Duration = Duration::from_secs(60);

/// Settings key: when backups are made, a name in [`SCHEDULES`].
const SCHEDULE_SETTING: &str = "backup.schedule";
/// Settings key: the folder they go in, if not the default one.
const FOLDER_SETTING: &str = "backup.folder";
/// Settings key: how many are kept.
const KEEP_SETTING: &str = "backup.keep";

const DEFAULT_KEEP: usize = 10;
const MAX_KEEP: usize = 999;

/// When backups are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Schedule {
    Off,
    Launch,
    Every(Duration),
    Quit,
}

const MINUTE: u64 = 60;

/// The choices in Settings, in order: the name saved, the one shown, and
/// what it means.
const SCHEDULES: [(&str, &str, Schedule); 6] = [
    ("off", "Off", Schedule::Off),
    ("launch", "At Launch", Schedule::Launch),
    (
        "half-hour",
        "Every 30 Minutes",
        Schedule::Every(Duration::from_secs(30 * MINUTE)),
    ),
    (
        "hour",
        "Every Hour",
        Schedule::Every(Duration::from_secs(60 * MINUTE)),
    ),
    (
        "day",
        "Every Day",
        Schedule::Every(Duration::from_secs(24 * 60 * MINUTE)),
    ),
    ("quit", "When Quitting", Schedule::Quit),
];

/// The backups made while OpenPresenter runs.
#[derive(Default)]
pub(crate) struct BackupState {
    /// Starts the next one.
    timer: slint::Timer,
    running: bool,
    /// The last one wasn't made: nothing had changed since the one before.
    unchanged: bool,
    /// Why the last one failed.
    problem: Option<String>,
    /// What the Restore pop-up lists.
    listed: Vec<Backup>,
}

impl Controller {
    fn backup_setting(&self, key: &str) -> Option<String> {
        self.database()?.setting(key).ok().flatten()
    }

    /// The chosen schedule's place in [`SCHEDULES`].
    fn schedule_index(&self) -> usize {
        self.backup_setting(SCHEDULE_SETTING)
            .and_then(|name| SCHEDULES.iter().position(|(saved, ..)| *saved == name))
            .unwrap_or(0)
    }

    fn schedule(&self) -> Schedule {
        SCHEDULES[self.schedule_index()].2
    }

    fn backups_kept(&self) -> usize {
        self.backup_setting(KEEP_SETTING)
            .and_then(|text| text.parse().ok())
            .map_or(DEFAULT_KEEP, clamp_keep)
    }

    /// The folder backups go in, and whether it is the default one.
    fn backup_folder(&self) -> Result<(PathBuf, bool), DbError> {
        match self
            .backup_setting(FOLDER_SETTING)
            .filter(|folder| !folder.is_empty())
        {
            Some(folder) => Ok((folder.into(), false)),
            None => Ok((Place::here()?.default_backup_folder(), true)),
        }
    }

    /// Once the window is up: makes the launch's backup, or the one that is
    /// due.
    pub fn start_backups(&mut self) {
        match self.schedule() {
            Schedule::Launch => self.back_up(None),
            Schedule::Every(interval) => self.back_up(Some(interval)),
            Schedule::Off | Schedule::Quit => {}
        }
    }

    /// "Back Up Now", whatever the schedule.
    pub fn back_up_now(&mut self) {
        self.back_up(None);
    }

    /// Backs the library up in the background; with `interval`, only if the
    /// newest backup is that old.
    fn back_up(&mut self, interval: Option<Duration>) {
        self.backups.timer.stop();
        if self.backups.running {
            return; // The next is planned when it ends.
        }
        let folders = Place::here().and_then(|place| Ok((place.folder(), self.backup_folder()?.0)));
        let (library, folder) = match folders {
            Ok(folders) => folders,
            Err(error) => return self.backup_ended(Err(error), None),
        };
        let keep = self.backups_kept();
        self.backups.running = true;
        self.backups.unchanged = false;
        let spawned = std::thread::Builder::new()
            .name("backup".into())
            .spawn(move || {
                let left = interval.and_then(|interval| {
                    let newest = database::backups_in(&folder)
                        .first()
                        .map(|newest| newest.made);
                    time_left(newest, chrono::Local::now().naive_local(), interval)
                });
                let result = match left {
                    Some(_) => Ok(None),
                    None => database::make_backup(&library, &folder, keep, &mut |_| {
                        ControlFlow::Continue(())
                    }),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|c| c.backup_ended(result, left));
                });
            });
        if let Err(error) = spawned {
            self.backups.running = false;
            tracing::warn!(%error, "couldn't start a backup");
        }
        self.show_backup_status();
    }

    /// A backup was made, wasn't needed yet (it is due in `left`), or
    /// failed: plans the next one.
    fn backup_ended(&mut self, result: Result<Option<PathBuf>, DbError>, left: Option<Duration>) {
        self.backups.running = false;
        self.backups.unchanged = left.is_none() && matches!(result, Ok(None));
        self.note_backup(result);
        if let Schedule::Every(interval) = self.schedule() {
            self.backups.timer.start(
                slint::TimerMode::SingleShot,
                left.unwrap_or(interval).min(interval),
                backup_due,
            );
        }
        self.show_backup_status();
    }

    /// Remembers why a backup failed, for Settings.
    fn note_backup(&mut self, result: Result<Option<PathBuf>, DbError>) {
        self.backups.problem = match result {
            Ok(Some(file)) => {
                tracing::info!(file = %file.display(), "backed up the library");
                None
            }
            Ok(None) => None,
            Err(error) => {
                tracing::warn!(%error, "couldn't back up the library");
                Some(error.to_string())
            }
        };
    }

    /// Quitting with "When Quitting" chosen: backs up behind the progress
    /// pop-up, then quits. False if there is nothing to wait for.
    pub(crate) fn back_up_then_quit(&mut self) -> bool {
        if self.schedule() != Schedule::Quit {
            return false;
        }
        let folders = Place::here().and_then(|place| Ok((place.folder(), self.backup_folder()?.0)));
        let Ok((library, folder)) = folders else {
            return false;
        };
        let keep = self.backups_kept();
        let Some(stopped) = self.start_library_work("Backing up the library", "Skip") else {
            return false;
        };
        let spawned = std::thread::Builder::new()
            .name("backup".into())
            .spawn(move || {
                let mut progress = report_progress(stopped);
                let result = database::make_backup(&library, &folder, keep, &mut progress);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|c| c.last_backup_ended(result));
                });
            });
        if spawned.is_err() {
            self.end_library_work();
        }
        spawned.is_ok()
    }

    fn last_backup_ended(&mut self, result: Result<Option<PathBuf>, DbError>) {
        self.end_library_work();
        if !matches!(result, Err(DbError::Canceled)) {
            self.note_backup(result);
        }
        if let Some(problem) = &self.backups.problem {
            show_error("Couldn't back up the library", problem);
        }
        self.finish_quitting();
        let _ = slint::quit_event_loop();
    }
}

/// The timer: the next backup is due.
fn backup_due() {
    let free = crate::controller::try_with_controller(|controller| {
        if let Schedule::Every(interval) = controller.schedule() {
            controller.back_up(Some(interval));
        }
    });
    if !free {
        // A dialog is open.
        slint::Timer::single_shot(RETRY_DELAY, backup_due);
    }
}

/// How long until the next backup is due. `None`: now.
fn time_left(
    newest: Option<NaiveDateTime>,
    now: NaiveDateTime,
    interval: Duration,
) -> Option<Duration> {
    // One from the future: the clock was changed, so don't wait for it.
    let age = (now - newest?).to_std().ok()?;
    interval.checked_sub(age).filter(|left| !left.is_zero())
}

fn clamp_keep(keep: usize) -> usize {
    keep.clamp(1, MAX_KEEP)
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/settings/backups.rs"]
mod tests;
