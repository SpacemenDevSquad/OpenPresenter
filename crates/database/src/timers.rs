//! The quick menu's timers, in order.

use crate::Database;
use crate::error::DbError;
use rusqlite::params;

/// A timer's row id.
pub type TimerId = i64;

impl Database {
    /// Every timer, in the order they are listed.
    pub fn timers(&self) -> Result<Vec<(TimerId, model::Timer)>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name, counts, keep_counting FROM timers ORDER BY position, id")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, TimerId>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })?;
        let mut timers = Vec::new();
        for row in rows {
            let (id, name, counts, keep_counting) = row?;
            timers.push((
                id,
                model::Timer {
                    name,
                    counts: serde_json::from_str(&counts)?,
                    keep_counting,
                },
            ));
        }
        Ok(timers)
    }

    /// Adds a timer at the end of the list.
    pub fn add_timer(&self, added: &model::Timer) -> Result<TimerId, DbError> {
        self.connection.execute(
            "INSERT INTO timers (position, name, counts, keep_counting)
             VALUES ((SELECT COALESCE(MAX(position), -1) + 1 FROM timers), ?1, ?2, ?3)",
            params![
                added.name,
                serde_json::to_string(&added.counts)?,
                added.keep_counting
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Saves an edited timer.
    pub fn save_timer(&self, id: TimerId, saved: &model::Timer) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE timers SET name = ?1, counts = ?2, keep_counting = ?3 WHERE id = ?4",
            params![
                saved.name,
                serde_json::to_string(&saved.counts)?,
                saved.keep_counting,
                id
            ],
        )?;
        Ok(())
    }

    /// Deletes a timer.
    pub fn delete_timer(&self, id: TimerId) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM timers WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/timers.rs"]
mod tests;
