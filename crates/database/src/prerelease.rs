//! Setting aside a library from before version 1.

use crate::error::DbError;
use crate::paths::default_path;
use crate::schema::APPLICATION_ID;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// A database's `user_version` and `application_id`.
pub(crate) fn versions(connection: &Connection) -> Result<(u32, i32), DbError> {
    let version = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let application = connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    Ok((version, application))
}

/// At the operator's startup, before anything opens the database: if it is
/// from a pre-release version (no [`APPLICATION_ID`]), renames it to
/// `openpresenter-damaged-<date and time>.db` beside it, so 1.0 starts with
/// an empty library (ADR-0004). Nothing is deleted. Returns the new name,
/// if it was renamed.
pub fn set_aside_prerelease() -> Result<Option<PathBuf>, DbError> {
    match default_path() {
        Ok(path) => set_aside_prerelease_at(&path),
        Err(_) => Ok(None),
    }
}

fn set_aside_prerelease_at(path: &Path) -> Result<Option<PathBuf>, DbError> {
    if !path.exists() {
        return Ok(None);
    }
    let (version, application) = {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        versions(&connection)?
    };
    if version == 0 || application == APPLICATION_ID {
        return Ok(None);
    }
    let folder = path.parent().unwrap_or(Path::new("."));
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let aside = folder.join(format!("openpresenter-damaged-{stamp}.db"));
    let rename = |from: &Path, to: &Path| {
        std::fs::rename(from, to).map_err(|source| DbError::Folder {
            path: from.to_path_buf(),
            source,
        })
    };
    rename(path, &aside)?;
    // Its write-ahead log holds its latest changes: they go with it.
    for ending in ["-wal", "-shm"] {
        let mut from = path.as_os_str().to_owned();
        from.push(ending);
        let from = PathBuf::from(from);
        if from.exists() {
            let mut to = aside.as_os_str().to_owned();
            to.push(ending);
            rename(&from, Path::new(&to))?;
        }
    }
    Ok(Some(aside))
}

#[cfg(test)]
#[path = "../tests/unit/prerelease.rs"]
mod tests;
