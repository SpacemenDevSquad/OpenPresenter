//! Searching and exporting presentations.

use crate::Database;
use crate::error::DbError;
use crate::library::categories::CategoryFilter;
use crate::library::decks::DeckSummary;
use rusqlite::params;

impl Database {
    /// Decks matching `query` in `filter`. Each word typed is matched as the
    /// start of a word in the title or lyrics ("amaz gra" finds "Amazing
    /// Grace"), with title matches first. An empty query lists every deck
    /// in `filter` by title.
    pub fn search(&self, query: &str, filter: CategoryFilter) -> Result<Vec<DeckSummary>, DbError> {
        let (filter_sql, filter_id) = match filter {
            CategoryFilter::All => ("1", None),
            CategoryFilter::Category(id) => ("decks.category_id = ?2", Some(id)),
        };
        let words = search_terms(query);
        let sql = if words.is_empty() {
            format!(
                "SELECT decks.id, decks.title, categories.name
                 FROM decks LEFT JOIN categories ON categories.id = decks.category_id
                 WHERE ?1 = ?1 AND {filter_sql}
                 ORDER BY decks.title COLLATE NOCASE"
            )
        } else {
            format!(
                "SELECT decks.id, decks.title, categories.name
                 FROM decks_search
                 JOIN decks ON decks.id = decks_search.rowid
                 LEFT JOIN categories ON categories.id = decks.category_id
                 WHERE decks_search MATCH ?1 AND {filter_sql}
                 ORDER BY bm25(decks_search, 10.0, 1.0), decks.title COLLATE NOCASE"
            )
        };
        let mut statement = self.connection.prepare(&sql)?;
        let map = |row: &rusqlite::Row<'_>| {
            Ok(DeckSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
            })
        };
        let rows = match filter_id {
            Some(id) => statement.query_map(params![words, id], map)?,
            None => statement.query_map(params![words], map)?,
        };
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// The whole library, for exporting.
    pub fn export_library(&self) -> Result<model::Library, DbError> {
        let categories = self
            .categories()?
            .into_iter()
            .map(|category| category.name)
            .collect();
        let mut decks = Vec::new();
        for summary in self.search("", CategoryFilter::All)? {
            if let Some(deck) = self.deck(summary.id)? {
                decks.push(deck);
            }
        }
        Ok(model::Library { categories, decks })
    }
}

/// Turns what the user typed into an FTS5 query: each word becomes a
/// quoted prefix search, so punctuation or FTS syntax in the input can't
/// break the query. Empty if nothing searchable was typed.
fn search_terms(query: &str) -> String {
    query
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\"*"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
#[path = "../../tests/unit/library/search.rs"]
mod tests;
