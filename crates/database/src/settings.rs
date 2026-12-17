//! Settings by name.

use crate::Database;
use crate::error::DbError;
use rusqlite::OptionalExtension;

impl Database {
    /// A user setting, if set.
    pub fn setting(&self, key: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    /// Saves a user setting.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}
