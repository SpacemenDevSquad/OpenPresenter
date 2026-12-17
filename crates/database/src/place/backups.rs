//! Backups of the library (ADR-0004).
//!
//! A backup folder holds one database file per backup, named with its date,
//! and one `media` folder they share: each video and sound is there once,
//! for as long as a backup uses it. Pictures are inside the databases.

use crate::error::DbError;
use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::copying::{copy_database, copy_media, file_error, media_files};
use crate::place::location::Place;
use chrono::NaiveDateTime;
use std::collections::HashSet;
use std::io::Read;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// The folder for backups inside the settings folder.
const DEFAULT_FOLDER: &str = "Backups";

/// The folder for backups inside one the user picks, so they never mix with
/// other files.
const OWN_FOLDER: &str = "OpenPresenter Backups";

/// A backup's file name: the date and time it was made.
const NAME_FORMAT: &str = "OpenPresenter %Y-%m-%d %H-%M-%S.db";

/// One backup at a time: they share the unfinished file.
static MAKING: Mutex<()> = Mutex::new(());

/// A backup that is being made.
const UNFINISHED: &str = "unfinished-backup.db";

/// How many bytes of two backups are compared at a time.
const COMPARED_AT_ONCE: usize = 1 << 18;

/// One backup of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    /// Its database file.
    pub file: PathBuf,
    /// When it was made, in local time.
    pub made: NaiveDateTime,
}

impl Place {
    /// Where backups go unless the user chooses another folder: always in
    /// the settings folder, wherever the library is.
    pub fn default_backup_folder(&self) -> PathBuf {
        self.default_folder().join(DEFAULT_FOLDER)
    }
}

/// The folder backups go in when the user picks `picked`: that one if it
/// is one for backups already, else one of their own inside it.
pub fn backup_folder_in(picked: &Path) -> PathBuf {
    if picked.file_name().is_some_and(|name| name == OWN_FOLDER) || !backups_in(picked).is_empty() {
        picked.to_path_buf()
    } else {
        picked.join(OWN_FOLDER)
    }
}

/// The backups in `folder`, newest first.
pub fn backups_in(folder: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut backups: Vec<Backup> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let made = NaiveDateTime::parse_from_str(name.to_str()?, NAME_FORMAT).ok()?;
            Some(Backup {
                file: entry.path(),
                made,
            })
        })
        .collect();
    backups.sort_by_key(|backup| std::cmp::Reverse(backup.made));
    backups
}

/// Backs up the library in the folder `library` into `folder`, then deletes
/// all but the newest `keep` backups. `None` if nothing changed since the
/// last one. `progress` hears 0 to 1, and can stop it. The library can be
/// in use meanwhile. Blocking.
pub fn make_backup(
    library: &Path,
    folder: &Path,
    keep: usize,
    progress: &mut dyn FnMut(f32) -> ControlFlow<()>,
) -> Result<Option<PathBuf>, DbError> {
    // A panic while making one leaves nothing that the next can't replace.
    let _making = MAKING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let started = SystemTime::now();
    let newest = backups_in(folder).into_iter().next();
    if let Some(newest) = &newest
        && unchanged_since(library, &newest.file)
    {
        return Ok(None);
    }
    // Only the folder itself: if the one it is in isn't there, its drive
    // isn't connected.
    if !folder.is_dir() {
        std::fs::create_dir(folder).map_err(file_error(folder))?;
    }
    let unfinished = folder.join(UNFINISHED);
    let made = fill_backup(library, folder, &unfinished, newest, progress);
    if !matches!(made, Ok(true)) {
        let _ = std::fs::remove_file(&unfinished);
        return made.map(|_| None);
    }
    set_time(&unfinished, started);
    let name = chrono::Local::now().format(NAME_FORMAT).to_string();
    let file = folder.join(name);
    std::fs::rename(&unfinished, &file).map_err(file_error(&file))?;
    delete_old(folder, keep.max(1));
    Ok(Some(file))
}

/// Makes the backup's database and copies its media. False if it is the
/// same as the newest one.
fn fill_backup(
    library: &Path,
    folder: &Path,
    unfinished: &Path,
    newest: Option<Backup>,
    progress: &mut dyn FnMut(f32) -> ControlFlow<()>,
) -> Result<bool, DbError> {
    let started = SystemTime::now();
    copy_database(&library.join(FILE_NAME), unfinished)?;
    if let Some(newest) = newest
        && same_content(unfinished, &newest.file).unwrap_or(false)
    {
        // So the next look at it is quick.
        set_time(&newest.file, started);
        return Ok(false);
    }
    copy_media(
        &library.join(MEDIA_FOLDER),
        &folder.join(MEDIA_FOLDER),
        &media_files(unfinished)?,
        false,
        progress,
    )?;
    Ok(true)
}

/// Whether the library's files are all older than the backup.
fn unchanged_since(library: &Path, backup: &Path) -> bool {
    let changed = |path: &Path| std::fs::metadata(path).and_then(|found| found.modified());
    let Ok(backed_up) = changed(backup) else {
        return false;
    };
    let log = library.join(format!("{FILE_NAME}-wal"));
    changed(&library.join(FILE_NAME)).is_ok_and(|time| time < backed_up)
        && (!log.exists() || changed(&log).is_ok_and(|time| time < backed_up))
}

/// Notes when the library was read, for [`unchanged_since`]. Without it, the
/// next backup only takes longer.
fn set_time(file: &Path, time: SystemTime) {
    let _ = std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|file| file.set_modified(time));
}

/// Whether two files hold the same bytes.
fn same_content(one: &Path, other: &Path) -> std::io::Result<bool> {
    let (mut one, mut other) = (std::fs::File::open(one)?, std::fs::File::open(other)?);
    let mut left = one.metadata()?.len();
    if left != other.metadata()?.len() {
        return Ok(false);
    }
    let (mut piece, mut other_piece) = (vec![0; COMPARED_AT_ONCE], vec![0; COMPARED_AT_ONCE]);
    while left > 0 {
        let length =
            usize::try_from(left).map_or(COMPARED_AT_ONCE, |left| left.min(COMPARED_AT_ONCE));
        one.read_exact(&mut piece[..length])?;
        other.read_exact(&mut other_piece[..length])?;
        if piece[..length] != other_piece[..length] {
            return Ok(false);
        }
        left -= length as u64;
    }
    Ok(true)
}

/// Deletes all but the newest `keep` backups, then the media files no
/// backup left uses.
fn delete_old(folder: &Path, keep: usize) {
    for old in backups_in(folder).into_iter().skip(keep) {
        let _ = std::fs::remove_file(old.file);
    }
    let mut used = HashSet::new();
    for backup in backups_in(folder) {
        // One that can't be read may need any of them: keep them all.
        let Ok(files) = media_files(&backup.file) else {
            return;
        };
        used.extend(files);
    }
    let media = folder.join(MEDIA_FOLDER);
    for file in list_media(&media) {
        if !used.contains(&file) {
            let _ = std::fs::remove_file(media.join(file));
        }
    }
}

/// Every file in a media folder and the folders in it, relative to it.
pub(crate) fn list_media(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut waiting = vec![PathBuf::new()];
    while let Some(inside) = waiting.pop() {
        let Ok(entries) = std::fs::read_dir(folder.join(&inside)) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = inside.join(entry.file_name());
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => waiting.push(file),
                Ok(kind) if kind.is_file() => files.push(file),
                _ => {}
            }
        }
    }
    files.sort();
    files
}

#[cfg(test)]
#[path = "../../tests/unit/place/backups.rs"]
mod tests;
