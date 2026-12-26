//! Moving the library, using another one, or restoring a backup.
//!
//! In three steps, because neither app may have the library open when it
//! changes place:
//!
//! 1. [`Place::prepare`], while OpenPresenter runs: copies the media files,
//!    which can take a while. Nothing is replaced yet.
//! 2. [`Place::start_change`] writes down what to do, and OpenPresenter
//!    quits.
//! 3. [`Place::finish_change`], at the next start, before the library is
//!    opened.
//!
//! Each step can be cut short (a crash, a full or unplugged drive) without
//! losing the library: the old one is deleted only once the new one is in
//! place, and what is written down stays until it is done.

use crate::error::DbError;
use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::backups::{list_media, make_backup};
use crate::place::copying::{
    Progress, check_backup, check_library, copy_database, copy_media, file_error, media_files,
};
use crate::place::location::{Place, holds_library};
use crate::prerelease::{rename_database, set_aside};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

/// What to do, written down in the settings folder between two runs.
const CHANGE_FILE: &str = "library-change.json";

/// Holds what is being copied in, until it takes its place.
pub(crate) const INCOMING: &str = "openpresenter-incoming";

/// What happens to the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryChange {
    /// It moves to this folder. A library already there is kept, in a
    /// folder of its own beside it.
    Move(PathBuf),
    /// The library already in this folder is used; the present one stays
    /// where it is.
    Use(PathBuf),
    /// This backup replaces it.
    Restore(PathBuf),
}

impl LibraryChange {
    fn name_and_path(&self) -> (&'static str, &Path) {
        match self {
            Self::Move(path) => ("move", path),
            Self::Use(path) => ("use", path),
            Self::Restore(path) => ("restore", path),
        }
    }
}

impl Place {
    /// Whether there is a library in `folder` already. An error if its
    /// library can't be used (a newer version's, or not one at all).
    pub fn library_in(&self, folder: &Path) -> Result<bool, DbError> {
        if !holds_library(folder) {
            return Ok(false);
        }
        check_library(&folder.join(FILE_NAME)).map(|()| true)
    }

    /// The slow part, while OpenPresenter runs. `progress` hears 0 to 1,
    /// and can stop it. Before a backup is restored, the present library is
    /// backed up beside it.
    pub fn prepare(
        &self,
        change: &LibraryChange,
        progress: &mut dyn FnMut(f32) -> ControlFlow<()>,
    ) -> Result<(), DbError> {
        let library = self.folder();
        let prepared = match change {
            LibraryChange::Move(to) => {
                let media = library.join(MEDIA_FOLDER);
                // Inside its own media folder, it would be deleted with it.
                if to.starts_with(&media) {
                    return Err(file_error(to)(std::io::Error::other(
                        "this folder is inside the library",
                    )));
                }
                let incoming = to.join(INCOMING);
                let files = list_media(&media);
                std::fs::create_dir_all(&incoming)
                    .map_err(file_error(to))
                    .and_then(|()| {
                        copy_media(&media, &incoming.join(MEDIA_FOLDER), &files, true, progress)
                    })
            }
            LibraryChange::Use(to) => check_library(&to.join(FILE_NAME)),
            LibraryChange::Restore(backup) => {
                // Refused now, while OpenPresenter runs, rather than after
                // it has quit to restore it.
                check_backup(backup)?;
                let beside = backup.parent().unwrap_or(Path::new("."));
                // The present one first, without removing older ones: the
                // one being restored may be the oldest. A damaged library
                // can't be copied; it is renamed aside instead.
                if check_library(&library.join(FILE_NAME)).is_ok() {
                    make_backup(&library, beside, usize::MAX, &mut |_| progress(0.0))?;
                }
                self.copy_backup(backup, progress)
            }
        };
        if prepared.is_err() {
            self.cancel_change(change);
        }
        prepared
    }

    /// Copies a backup beside the library, and its media into the media
    /// folder.
    fn copy_backup(&self, backup: &Path, progress: Progress<'_>) -> Result<(), DbError> {
        let library = self.folder();
        let incoming = library.join(INCOMING);
        std::fs::create_dir_all(&incoming).map_err(file_error(&incoming))?;
        copy_database(backup, &incoming.join(FILE_NAME))?;
        let from = backup.parent().unwrap_or(Path::new(".")).join(MEDIA_FOLDER);
        copy_media(
            &from,
            &library.join(MEDIA_FOLDER),
            &media_files(backup)?,
            false,
            progress,
        )
    }

    /// Writes the change down for the next start.
    pub fn start_change(&self, change: &LibraryChange) -> Result<(), DbError> {
        let (name, path) = change.name_and_path();
        let file = self.default_folder().join(CHANGE_FILE);
        let path = path
            .to_str()
            .ok_or_else(|| file_error(path)(std::io::Error::other("the name can't be written")))?;
        // Where it is moved from, as the location changes half way.
        let from = self.folder();
        let text = serde_json::json!({
            "change": name, "path": path, "from": from.to_string_lossy(),
        });
        let partial = file.with_extension("partial");
        std::fs::write(&partial, text.to_string()).map_err(file_error(&partial))?;
        std::fs::rename(&partial, &file).map_err(file_error(&file))
    }

    /// Forgets the change (OpenPresenter didn't quit after all), and deletes
    /// what was copied for it.
    pub fn cancel_change(&self, change: &LibraryChange) {
        let _ = std::fs::remove_file(self.default_folder().join(CHANGE_FILE));
        let folder = match change {
            LibraryChange::Move(to) => to.clone(),
            LibraryChange::Use(_) => return,
            LibraryChange::Restore(_) => self.folder(),
        };
        let _ = std::fs::remove_dir_all(folder.join(INCOMING));
        // Only if it was made for this, and so is empty.
        let _ = std::fs::remove_dir(folder);
    }

    /// The change waiting to be finished, and the folder it started from.
    fn waiting_change(&self) -> Option<(LibraryChange, PathBuf)> {
        let text = std::fs::read_to_string(self.default_folder().join(CHANGE_FILE)).ok()?;
        let value: serde_json::Value = serde_json::from_str(&text).ok()?;
        let path = PathBuf::from(value.get("path")?.as_str()?);
        let from = PathBuf::from(value.get("from")?.as_str()?);
        let change = match value.get("change")?.as_str()? {
            "move" => LibraryChange::Move(path),
            "use" => LibraryChange::Use(path),
            "restore" => LibraryChange::Restore(path),
            _ => return None,
        };
        Some((change, from))
    }

    /// Whether a change waits to be finished.
    pub fn is_changing(&self) -> bool {
        self.waiting_change().is_some()
    }

    /// Forgets the change waiting to be finished.
    pub fn cancel_waiting_change(&self) {
        if let Some((change, _)) = self.waiting_change() {
            self.cancel_change(&change);
        }
    }

    /// Finishes a change, at startup, while neither app has the library
    /// open. If it can't be done, the library stays as it was. `None`: none
    /// was waiting.
    pub fn finish_change(&self) -> Option<Result<LibraryChange, DbError>> {
        let (change, from) = self.waiting_change()?;
        let result = match &change {
            LibraryChange::Move(to) => self.finish_move(&from, to),
            LibraryChange::Use(to) => {
                check_library(&to.join(FILE_NAME)).and_then(|()| self.choose(to))
            }
            LibraryChange::Restore(backup) => self.finish_restore(backup),
        };
        self.cancel_change(&change);
        Some(result.map(|()| change))
    }

    fn finish_move(&self, from: &Path, to: &Path) -> Result<(), DbError> {
        // Cut short after the switch: only the old files are left to delete.
        if self.folder() != to {
            let incoming = to.join(INCOMING);
            let (new_file, new_media) = (incoming.join(FILE_NAME), incoming.join(MEDIA_FOLDER));
            std::fs::create_dir_all(&new_media).map_err(file_error(&new_media))?;
            let media = from.join(MEDIA_FOLDER);
            // What was added since it was prepared.
            copy_media(&media, &new_media, &list_media(&media), true, &mut |_| {
                ControlFlow::Continue(())
            })?;
            copy_database(&from.join(FILE_NAME), &new_file)?;
            keep_replaced(to)?;
            let place = to.join(MEDIA_FOLDER);
            std::fs::rename(&new_media, &place).map_err(file_error(&place))?;
            let place = to.join(FILE_NAME);
            std::fs::rename(&new_file, &place).map_err(file_error(&place))?;
            self.choose(to)?;
        }
        // It is in its new place: the old files can go. One that can't be
        // deleted does no harm.
        for ending in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(from.join(format!("{FILE_NAME}{ending}")));
        }
        let _ = std::fs::remove_dir_all(from.join(MEDIA_FOLDER));
        if from != self.default_folder() {
            // Only if it is empty.
            let _ = std::fs::remove_dir(from);
        }
        Ok(())
    }

    fn finish_restore(&self, backup: &Path) -> Result<(), DbError> {
        let library = self.folder();
        let (file, new_file) = (
            library.join(FILE_NAME),
            library.join(INCOMING).join(FILE_NAME),
        );
        // Copied again if it isn't there; media already copied is kept.
        // Checked again before it replaces anything: the backup may have
        // changed since, and a bad one must never take the library's place.
        if check_backup(&new_file).is_err() {
            check_backup(backup)?;
            self.copy_backup(backup, &mut |_| ControlFlow::Continue(()))?;
            check_backup(&new_file)?;
        }
        if file.exists() {
            match check_library(&file) {
                // Its backup was made; its write-ahead log must not be
                // taken for the restored one's.
                Ok(()) => {
                    for ending in ["-wal", "-shm"] {
                        let _ = std::fs::remove_file(library.join(format!("{FILE_NAME}{ending}")));
                    }
                }
                Err(_) => {
                    set_aside(&file)?;
                }
            }
        }
        std::fs::rename(&new_file, &file).map_err(file_error(&file))
    }
}

/// Puts a library already in `folder` (and any media) in a folder of its
/// own there, named with the date.
fn keep_replaced(folder: &Path) -> Result<(), DbError> {
    let (file, media) = (folder.join(FILE_NAME), folder.join(MEDIA_FOLDER));
    if !file.exists() && !media.exists() {
        return Ok(());
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let kept = folder.join(format!("Replaced Library {stamp}"));
    std::fs::create_dir_all(&kept).map_err(file_error(&kept))?;
    if media.exists() {
        std::fs::rename(&media, kept.join(MEDIA_FOLDER)).map_err(file_error(&media))?;
    }
    if file.exists() {
        rename_database(&file, &kept.join(FILE_NAME))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/place/change.rs"]
mod tests;
