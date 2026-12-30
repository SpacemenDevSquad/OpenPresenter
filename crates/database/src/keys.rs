//! The random keys of macros, props and timers, which slides' actions find
//! them by (ADR-0005). A key is made by SQLite when the row is added and is
//! never used again, here or in any other library, so a slide from another
//! computer, or one whose macro was deleted, finds nothing instead of the
//! wrong one.

use crate::Database;
use crate::error::DbError;

/// What a slide's action can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// A macro (ADR-0014).
    Macro,
    /// A prop (ADR-0010).
    Prop,
    /// A timer of the quick menu.
    Timer,
}

impl Keyed {
    fn table(self) -> &'static str {
        match self {
            Self::Macro => "macros",
            Self::Prop => "props",
            Self::Timer => "timers",
        }
    }
}

/// A macro, prop or timer: its row id, key and name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyedEntry {
    /// Its row id, which the rest of the app knows it by.
    pub id: i64,
    /// Its random key, which slides know it by.
    pub key: i64,
    /// Its name in its list.
    pub name: String,
}

impl Database {
    /// Every macro, prop or timer (`kind`), in its list's order, with its
    /// key.
    pub fn keyed(&self, kind: Keyed) -> Result<Vec<KeyedEntry>, DbError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, key, name FROM {} ORDER BY position, id",
            kind.table()
        ))?;
        let rows = statement.query_map([], |row| {
            Ok(KeyedEntry {
                id: row.get(0)?,
                key: row.get(1)?,
                name: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The row id of the macro, prop or timer (`kind`) with `key`; `None`
    /// if this library has none.
    pub fn id_for_key(&self, kind: Keyed, key: i64) -> Result<Option<i64>, DbError> {
        let mut statement = self
            .connection
            .prepare(&format!("SELECT id FROM {} WHERE key = ?1", kind.table()))?;
        let mut rows = statement.query([key])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/keys.rs"]
mod tests;
