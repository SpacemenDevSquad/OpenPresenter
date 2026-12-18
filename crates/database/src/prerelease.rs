//! Setting aside a library from before version 1, or from an earlier build
//! whose tables differ although the schema version is the same.

use crate::Database;
use crate::error::DbError;
use crate::paths::library_path;
use crate::schema::{APPLICATION_ID, SCHEMA_VERSION};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// A database's `user_version` and `application_id`.
pub(crate) fn versions(connection: &Connection) -> Result<(u32, i32), DbError> {
    let version = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let application = connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    Ok((version, application))
}

/// At the operator's startup, before anything opens the database: if it is
/// from a pre-release version (no [`APPLICATION_ID`]), or its tables aren't
/// the ones this build makes for its schema version (an earlier build,
/// before 1.0 changed version 1 in place), renames it to
/// `openpresenter-damaged-<date and time>.db` beside it, so 1.0 starts with
/// an empty library (ADR-0004). Nothing is deleted. Returns the new name,
/// if it was renamed.
pub fn set_aside_prerelease() -> Result<Option<PathBuf>, DbError> {
    match library_path() {
        Ok(path) => set_aside_prerelease_at(&path),
        Err(_) => Ok(None),
    }
}

fn set_aside_prerelease_at(path: &Path) -> Result<Option<PathBuf>, DbError> {
    if !path.exists() {
        return Ok(None);
    }
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let (version, application) = versions(&connection)?;
    let keep = version == 0
        || (application == APPLICATION_ID
            && (version != SCHEMA_VERSION || same_tables(&connection)?));
    drop(connection);
    if keep {
        return Ok(None);
    }
    set_aside(path).map(Some)
}

/// Whether `connection` has the tables, with the columns, this build makes
/// (compared with a fresh one in memory: about 2 ms at startup, in a
/// release build on an M1 Pro).
pub(crate) fn same_tables(connection: &Connection) -> Result<bool, DbError> {
    let fresh = Database::open_in_memory()?;
    Ok(tables(connection)? == tables(&fresh.connection)?)
}

/// Every table's name and column names, sorted.
fn tables(connection: &Connection) -> Result<Vec<(String, Vec<String>)>, DbError> {
    let names: Vec<String> = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut columns = connection.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY name")?;
    let mut tables = Vec::with_capacity(names.len());
    for name in names {
        let table_columns = columns
            .query_map([&name], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        tables.push((name, table_columns));
    }
    Ok(tables)
}

/// Renames the database at `path`, with its write-ahead log, to
/// `openpresenter-damaged-<date and time>.db` beside it.
pub(crate) fn set_aside(path: &Path) -> Result<PathBuf, DbError> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let aside = folder.join(format!("openpresenter-damaged-{stamp}.db"));
    rename_database(path, &aside)?;
    Ok(aside)
}

/// Renames a database. Its write-ahead log holds its latest changes: it
/// goes with it.
pub(crate) fn rename_database(from: &Path, to: &Path) -> Result<(), DbError> {
    for ending in ["", "-wal", "-shm"] {
        let with_ending = |path: &Path| {
            let mut name = path.as_os_str().to_owned();
            name.push(ending);
            PathBuf::from(name)
        };
        let from = with_ending(from);
        if ending.is_empty() || from.exists() {
            std::fs::rename(&from, with_ending(to))
                .map_err(|source| DbError::File { path: from, source })?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/prerelease.rs"]
mod tests;
