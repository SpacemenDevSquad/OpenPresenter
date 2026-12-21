//! Copying a library and its media files.

use crate::error::DbError;
use crate::paths::IMAGES_FOLDER;
use crate::prerelease::{same_tables, versions};
use crate::schema::{APPLICATION_ID, SCHEMA_VERSION};
use rusqlite::{Connection, OpenFlags};
use std::ops::ControlFlow;
use std::path::{Component, Path, PathBuf};

/// Hears how far along it is (0 to 1), and says whether to go on.
pub(crate) type Progress<'a> = &'a mut dyn FnMut(f32) -> ControlFlow<()>;

pub(crate) fn file_error(path: &Path) -> impl FnOnce(std::io::Error) -> DbError + '_ {
    move |source| DbError::File {
        path: path.to_path_buf(),
        source,
    }
}

/// Opens the library at `path` without making one, or changing it.
fn open_existing(path: &Path) -> Result<Connection, DbError> {
    if !path.is_file() {
        return Err(DbError::NotALibrary(path.to_path_buf()));
    }
    // Not read-only: the latest changes may still be in the write-ahead
    // log, which SQLite can need to write to while reading.
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(std::time::Duration::from_secs(2))?;
    Ok(connection)
}

/// Makes sure `path` is a library this version can open.
pub(crate) fn check_library(path: &Path) -> Result<(), DbError> {
    let connection = open_existing(path)?;
    let Ok((version, application)) = versions(&connection) else {
        return Err(DbError::NotALibrary(path.to_path_buf()));
    };
    if application != APPLICATION_ID {
        return Err(DbError::NotALibrary(path.to_path_buf()));
    }
    if version > SCHEMA_VERSION {
        return Err(DbError::NewerSchema(version));
    }
    Ok(())
}

/// Makes sure the backup at `path` can be restored, before anything is
/// replaced: a library of this version, with this build's tables, and
/// whole (SQLite's quick check, which reads every page).
pub(crate) fn check_backup(path: &Path) -> Result<(), DbError> {
    check_library(path)
        .map_err(damaged_if_unreadable)
        .map_err(|error| match error {
            // A database, but one SQLite can't read through.
            DbError::NotALibrary(_) if starts_like_sqlite(path) => DbError::DamagedBackup,
            error => error,
        })?;
    let connection = open_existing(path)?;
    let verdict: String = connection
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|error| damaged_if_unreadable(error.into()))?;
    if verdict != "ok" {
        return Err(DbError::DamagedBackup);
    }
    if !same_tables(&connection).map_err(damaged_if_unreadable)? {
        return Err(DbError::EarlierBackup);
    }
    Ok(())
}

/// Whether the file at `path` starts as every SQLite database does.
fn starts_like_sqlite(path: &Path) -> bool {
    use std::io::Read;
    let mut start = [0; 16];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| &start == b"SQLite format 3\0")
}

/// SQLite's "not a database" and "malformed" mean a damaged backup.
fn damaged_if_unreadable(error: DbError) -> DbError {
    match &error {
        DbError::Sqlite(rusqlite::Error::SqliteFailure(failure, _))
            if matches!(
                failure.code,
                rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt
            ) =>
        {
            DbError::DamagedBackup
        }
        _ => error,
    }
}

/// Copies the library at `from` into the new file `to`, whole and sound
/// even while it is being used.
pub(crate) fn copy_database(from: &Path, to: &Path) -> Result<(), DbError> {
    // SQLite only writes into a file that isn't there yet.
    match std::fs::remove_file(to) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(file_error(to)(error));
        }
        _ => {}
    }
    let name = to
        .to_str()
        .ok_or_else(|| file_error(to)(std::io::Error::other("the name can't be written")))?;
    open_existing(from)?.execute("VACUUM INTO ?1", [name])?;
    Ok(())
}

/// The media files the library at `database` uses, relative to its media
/// folder: videos and sounds, and the pictures in its `images` folder
/// (ADR-0009).
pub(crate) fn media_files(database: &Path) -> Result<Vec<PathBuf>, DbError> {
    let connection = open_existing(database)?;
    let mut statement = connection.prepare(&format!(
        "SELECT file FROM media
         UNION SELECT '{IMAGES_FOLDER}/' || id || '.' || kind FROM images
         ORDER BY 1"
    ))?;
    let files: Vec<String> = statement
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(files
        .into_iter()
        .map(PathBuf::from)
        // Never outside the media folder, whatever the file says.
        .filter(|file| {
            file.components()
                .all(|part| matches!(part, Component::Normal(_)))
        })
        .collect())
}

/// Copies `files` (relative paths) from one media folder to another. Those
/// already there are kept: a file's name is its content's fingerprint. One
/// missing from `from` is skipped, as the library can be used without it.
/// With `link`, nothing is copied where both folders are on one drive.
pub(crate) fn copy_media(
    from: &Path,
    to: &Path,
    files: &[PathBuf],
    link: bool,
    progress: Progress<'_>,
) -> Result<(), DbError> {
    let size = |path: &Path| std::fs::metadata(path).ok().map(|found| found.len());
    let waiting: Vec<(&PathBuf, u64)> = files
        .iter()
        .filter_map(|file| Some((file, size(&from.join(file))?)))
        .filter(|(file, length)| size(&to.join(file)) != Some(*length))
        .collect();
    let total: u64 = waiting.iter().map(|(_, length)| length).sum();
    let mut done = 0;
    for (file, length) in waiting {
        if progress(done as f32 / total.max(1) as f32).is_break() {
            return Err(DbError::Canceled);
        }
        let (source, target) = (from.join(file), to.join(file));
        if let Some(folder) = target.parent() {
            std::fs::create_dir_all(folder).map_err(file_error(folder))?;
        }
        let mut partial = target.clone().into_os_string();
        partial.push(".partial");
        let partial = PathBuf::from(partial);
        let _ = std::fs::remove_file(&partial);
        if !(link && std::fs::hard_link(&source, &partial).is_ok())
            && let Err(error) = std::fs::copy(&source, &partial)
        {
            let _ = std::fs::remove_file(&partial);
            // Deleted meanwhile: a converted video's first copy.
            if !source.exists() {
                continue;
            }
            return Err(file_error(&target)(error));
        }
        std::fs::rename(&partial, &target).map_err(file_error(&target))?;
        done += length;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/place/copying.rs"]
mod tests;
