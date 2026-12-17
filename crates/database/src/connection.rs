//! Opening the library, and changing it in one step.

use crate::Database;
use crate::error::DbError;
use rusqlite::Connection;
use std::path::Path;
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
        Self::set_up(Connection::open(path)?)
    }

    /// A private database in memory, for tests.
    pub fn open_in_memory() -> Result<Self, DbError> {
        Self::set_up(Connection::open_in_memory()?)
    }

    fn set_up(connection: Connection) -> Result<Self, DbError> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        // Write-ahead logging lets one app read while the other writes.
        // (In-memory databases answer "memory"; that's fine.)
        let _: String = connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        connection.execute_batch("PRAGMA foreign_keys = ON;")?;
        let database = Self { connection };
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
