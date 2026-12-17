//! Categories.

use crate::Database;
use crate::error::DbError;
use rusqlite::params;

/// A category's row id.
pub type CategoryId = i64;

/// A category, with how many decks it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    /// Row id.
    pub id: CategoryId,
    /// Name.
    pub name: String,
    /// Number of decks in it.
    pub deck_count: u32,
}

/// Which decks to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryFilter {
    /// Every deck, including those with no category.
    All,
    /// Decks in one category.
    Category(CategoryId),
}

impl Database {
    /// Every category, by name, with its deck count.
    pub fn categories(&self) -> Result<Vec<Category>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT categories.id, categories.name, COUNT(decks.id)
             FROM categories LEFT JOIN decks ON decks.category_id = categories.id
             GROUP BY categories.id
             ORDER BY categories.name COLLATE NOCASE",
        )?;
        let categories = statement
            .query_map([], |row| {
                Ok(Category {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    deck_count: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(categories)
    }

    /// The category with this name (ignoring case), creating it if needed.
    pub fn category_named(&self, name: &str) -> Result<CategoryId, DbError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::EmptyName);
        }
        self.connection.execute(
            "INSERT INTO categories(name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
            [name],
        )?;
        Ok(self.connection.query_row(
            "SELECT id FROM categories WHERE name = ?1",
            [name],
            |row| row.get(0),
        )?)
    }

    /// Renames a category. Fails if another category already has the name.
    pub fn rename_category(&self, id: CategoryId, name: &str) -> Result<(), DbError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::EmptyName);
        }
        self.connection.execute(
            "UPDATE categories SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        Ok(())
    }

    /// Deletes a category. Its decks stay, with no category.
    pub fn delete_category(&self, id: CategoryId) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM categories WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/library/categories.rs"]
mod tests;
