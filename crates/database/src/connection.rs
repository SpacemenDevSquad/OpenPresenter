//! Opening the library, and changing it in one step.

use crate::Database;
use crate::error::DbError;
use rusqlite::Connection;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// How long to wait for the other app to finish writing before giving up.
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

impl Database {
    /// Opens (or creates) the database at `path`, creating its folder and
    /// tables as needed.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|source| DbError::Folder {
                path: folder.to_path_buf(),
                source,
            })?;
        }
        let media_folder = path
            .parent()
            .unwrap_or(Path::new("."))
            .join(crate::paths::MEDIA_FOLDER);
        Self::set_up(Connection::open(path)?, media_folder, false)
    }

    /// A private database in memory, for tests. Its pictures go in a
    /// temporary folder, deleted when it closes.
    pub fn open_in_memory() -> Result<Self, DbError> {
        static OPENED: AtomicU32 = AtomicU32::new(0);
        let media_folder = std::env::temp_dir().join(format!(
            "openpresenter-memory-{}-{}",
            std::process::id(),
            OPENED.fetch_add(1, Ordering::Relaxed)
        ));
        Self::set_up(Connection::open_in_memory()?, media_folder, true)
    }

    fn set_up(
        connection: Connection,
        media_folder: std::path::PathBuf,
        temporary_folder: bool,
    ) -> Result<Self, DbError> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        // Write-ahead logging lets one app read while the other writes.
        // (In-memory databases answer "memory"; that's fine.)
        let _: String = connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        connection.execute_batch("PRAGMA foreign_keys = ON;")?;
        let database = Self {
            connection,
            media_folder,
            temporary_folder,
        };
        database.migrate()?;
        Ok(database)
    }

    /// How long to wait for the other app to finish a write before giving
    /// up (2 seconds by default). The output engine uses a short one so a
    /// write can never stall its window thread for long; reads never wait in
    /// write-ahead-log mode.
    pub fn set_busy_timeout(&self, timeout: Duration) -> Result<(), DbError> {
        self.connection.busy_timeout(timeout)?;
        Ok(())
    }

    /// A number that changes whenever **another** connection (the other
    /// app) commits a change. Cheap to call; used to notice edits without
    /// reading everything again.
    pub fn data_version(&self) -> Result<i64, DbError> {
        Ok(self
            .connection
            .query_row("PRAGMA data_version", [], |row| row.get(0))?)
    }

    /// Runs `work` in one transaction: all of it is saved, or none of it.
    /// Used for imports, which add many decks.
    pub fn in_transaction<T>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        self.connection.execute_batch("BEGIN")?;
        match work(self) {
            Ok(value) => {
                self.connection.execute_batch("COMMIT")?;
                Ok(value)
            }
            Err(error) => {
                let _ = self.connection.execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/connection.rs"]
mod tests;
