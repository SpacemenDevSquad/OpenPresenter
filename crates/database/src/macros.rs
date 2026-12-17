//! Macros, in order.

use crate::Database;
use crate::error::DbError;
use rusqlite::params;

/// A macro's row id (ADR-0014).
pub type MacroId = i64;

impl Database {
    /// Every macro (ADR-0014), in the order they are listed.
    pub fn macros(&self) -> Result<Vec<(MacroId, model::Macro)>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, stacks, symbol, pinned, hotkey FROM macros
                 ORDER BY position, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, MacroId>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, bool>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut macros = Vec::new();
        for row in rows {
            let (id, name, stacks, symbol, pinned, hotkey) = row?;
            macros.push((
                id,
                model::Macro {
                    name,
                    stacks: serde_json::from_str(&stacks)?,
                    symbol: symbol_of(&symbol),
                    pinned,
                    hotkey,
                },
            ));
        }
        Ok(macros)
    }

    /// Adds a macro at the end of the list.
    pub fn add_macro(&self, added: &model::Macro) -> Result<MacroId, DbError> {
        self.connection.execute(
            "INSERT INTO macros (position, name, stacks, symbol, pinned, hotkey)
             VALUES ((SELECT COALESCE(MAX(position), -1) + 1 FROM macros), ?1, ?2, ?3, ?4, ?5)",
            params![
                added.name,
                serde_json::to_string(&added.stacks)?,
                symbol_name(added.symbol),
                added.pinned,
                added.hotkey
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Saves an edited macro (its name, blocks, symbol, pin and hotkey).
    pub fn save_macro(&self, id: MacroId, saved: &model::Macro) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE macros SET name = ?1, stacks = ?2, symbol = ?3, pinned = ?4, hotkey = ?5
             WHERE id = ?6",
            params![
                saved.name,
                serde_json::to_string(&saved.stacks)?,
                symbol_name(saved.symbol),
                saved.pinned,
                saved.hotkey,
                id
            ],
        )?;
        Ok(())
    }

    /// Deletes a macro.
    pub fn delete_macro(&self, id: MacroId) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM macros WHERE id = ?1", [id])?;
        Ok(())
    }
}

/// How a macro's symbol is stored: its name ("Star").
fn symbol_name(symbol: model::MacroSymbol) -> String {
    format!("{symbol:?}")
}

/// A stored symbol name; the default symbol if it isn't known.
fn symbol_of(name: &str) -> model::MacroSymbol {
    model::MacroSymbol::ALL
        .into_iter()
        .find(|symbol| symbol_name(*symbol) == name)
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "../tests/unit/macros.rs"]
mod tests;
