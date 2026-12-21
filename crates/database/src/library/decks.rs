//! Presentations.

use crate::Database;
use crate::error::DbError;
use crate::library::categories::CategoryId;
use model::{DeckInfo, LibraryDeck, Slide, SlideSize, title_key};
use rusqlite::{OptionalExtension, params};

/// A deck's row id.
pub type DeckId = i64;

/// One row of a deck list or search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckSummary {
    /// Row id.
    pub id: DeckId,
    /// Title.
    pub title: String,
    /// Category name, if any.
    pub category: Option<String>,
}

/// What to do when a deck with the same title (see [`title_key`]) already
/// exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnSameTitle {
    /// Replace the existing deck, keeping its place.
    Overwrite,
    /// Save the new deck as "Title (2)" (or the next free number).
    KeepBoth,
    /// Leave the existing deck and don't add the new one.
    Skip,
}

/// What [`Database::add_deck`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// Saved as a new deck (possibly under a numbered title).
    New(DeckId),
    /// Replaced the existing deck.
    Overwrote(DeckId),
    /// Nothing changed (same title, [`OnSameTitle::Skip`]).
    Skipped,
}

impl Database {
    /// The deck whose title counts as the same as `title`, if any.
    pub fn deck_with_title(&self, title: &str) -> Result<Option<DeckId>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT id FROM decks WHERE title_key = ?1",
                [title_key(title)],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Adds a deck (creating its category if needed). `on_same_title` says
    /// what to do if a deck with the same title already exists.
    pub fn add_deck(
        &self,
        deck: &LibraryDeck,
        on_same_title: OnSameTitle,
    ) -> Result<Added, DbError> {
        let category_id = match &deck.category {
            Some(name) if !name.trim().is_empty() => Some(self.category_named(name)?),
            _ => None,
        };
        let slides = serde_json::to_string(&deck.slides)?;
        let transition = serde_json::to_string(&deck.transition)?;
        let lyrics = lyrics_of(&deck.slides);
        let now = unix_time();

        let mut title = deck.title.trim().to_string();
        if let Some(existing) = self.deck_with_title(&title)? {
            match on_same_title {
                OnSameTitle::Skip => return Ok(Added::Skipped),
                OnSameTitle::Overwrite => {
                    self.connection.execute(
                        "UPDATE decks SET title = ?1, category_id = ?2, slides = ?3,
                                lyrics = ?4, modified = ?5, slide_width = ?6,
                                slide_height = ?7, transition = ?8, author = ?9,
                                copyright = ?10, ccli_number = ?11
                         WHERE id = ?12",
                        params![
                            title,
                            category_id,
                            slides,
                            lyrics,
                            now,
                            deck.slide_size.width,
                            deck.slide_size.height,
                            transition,
                            deck.info.author,
                            deck.info.copyright,
                            deck.info.ccli_number,
                            existing
                        ],
                    )?;
                    self.set_deck_images(existing, &deck.slides)?;
                    return Ok(Added::Overwrote(existing));
                }
                OnSameTitle::KeepBoth => title = self.free_numbered_title(&title)?,
            }
        }
        self.connection.execute(
            "INSERT INTO decks(title, title_key, category_id, slides, lyrics, modified,
                               slide_width, slide_height, transition, author, copyright,
                               ccli_number)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                title,
                title_key(&title),
                category_id,
                slides,
                lyrics,
                now,
                deck.slide_size.width,
                deck.slide_size.height,
                transition,
                deck.info.author,
                deck.info.copyright,
                deck.info.ccli_number
            ],
        )?;
        let id = self.connection.last_insert_rowid();
        self.set_deck_images(id, &deck.slides)?;
        Ok(Added::New(id))
    }

    /// "Title (2)", or the next number that's free.
    fn free_numbered_title(&self, title: &str) -> Result<String, DbError> {
        for number in 2.. {
            let candidate = format!("{title} ({number})");
            if self.deck_with_title(&candidate)?.is_none() {
                return Ok(candidate);
            }
        }
        unreachable!("an unbounded range always finds a free number")
    }

    /// One deck, if it exists.
    pub fn deck(&self, id: DeckId) -> Result<Option<LibraryDeck>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT decks.title, categories.name, decks.slides,
                        decks.slide_width, decks.slide_height, decks.transition,
                        decks.author, decks.copyright, decks.ccli_number
                 FROM decks LEFT JOIN categories ON categories.id = decks.category_id
                 WHERE decks.id = ?1",
                [id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                        SlideSize {
                            width: row.get(3)?,
                            height: row.get(4)?,
                        },
                        row.get::<_, String>(5)?,
                        DeckInfo {
                            author: row.get(6)?,
                            copyright: row.get(7)?,
                            ccli_number: row.get(8)?,
                        },
                    ))
                },
            )
            .optional()?;
        let Some((title, category, slides, slide_size, transition, info)) = row else {
            return Ok(None);
        };
        Ok(Some(LibraryDeck {
            title,
            category,
            slide_size,
            slides: serde_json::from_str::<Vec<Slide>>(&slides)?,
            transition: serde_json::from_str(&transition)?,
            info,
        }))
    }

    /// Saves an edited deck's slides, slide size, transition and song details
    /// (the slide editor saves library decks directly, ADR-0006). Its title
    /// and category aren't changed.
    pub fn save_deck(&self, id: DeckId, deck: &LibraryDeck) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE decks SET slides = ?1, lyrics = ?2, slide_width = ?3, slide_height = ?4,
                              transition = ?5, modified = ?6, author = ?7, copyright = ?8,
                              ccli_number = ?9
             WHERE id = ?10",
            params![
                serde_json::to_string(&deck.slides)?,
                lyrics_of(&deck.slides),
                deck.slide_size.width,
                deck.slide_size.height,
                serde_json::to_string(&deck.transition)?,
                unix_time(),
                deck.info.author,
                deck.info.copyright,
                deck.info.ccli_number,
                id
            ],
        )?;
        self.set_deck_images(id, &deck.slides)?;
        Ok(())
    }

    /// Renames a deck. Fails with [`DbError::TitleTaken`] if another deck
    /// already has a title that counts as the same (ignoring capitals and
    /// extra spaces), and with [`DbError::EmptyName`] for an empty title.
    pub fn rename_deck(&self, id: DeckId, title: &str) -> Result<(), DbError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(DbError::EmptyName);
        }
        if self
            .deck_with_title(title)?
            .is_some_and(|existing| existing != id)
        {
            return Err(DbError::TitleTaken(title.to_string()));
        }
        self.connection.execute(
            "UPDATE decks SET title = ?1, title_key = ?2, modified = ?3 WHERE id = ?4",
            params![title, title_key(title), unix_time(), id],
        )?;
        Ok(())
    }

    /// Adds a copy of a deck, titled `Title [1]` (or the next free number),
    /// in the same category. `None` if the deck doesn't exist.
    pub fn duplicate_deck(&self, id: DeckId) -> Result<Option<DeckId>, DbError> {
        let Some(mut deck) = self.deck(id)? else {
            return Ok(None);
        };
        deck.title = model::duplicate_title(&deck.title, |title| {
            // A failed lookup counts as taken, so the copy never overwrites.
            self.deck_with_title(title)
                .map_or(true, |existing| existing.is_some())
        });
        match self.add_deck(&deck, OnSameTitle::KeepBoth)? {
            Added::New(new) | Added::Overwrote(new) => Ok(Some(new)),
            Added::Skipped => Ok(None),
        }
    }

    /// Moves a deck to a category, or to no category with `None`.
    pub fn set_deck_category(
        &self,
        id: DeckId,
        category: Option<CategoryId>,
    ) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE decks SET category_id = ?1, modified = ?2 WHERE id = ?3",
            params![category, unix_time(), id],
        )?;
        Ok(())
    }

    /// Deletes a deck from the library.
    pub fn delete_deck(&self, id: DeckId) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM decks WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Deletes every deck. Categories stay, empty.
    pub fn clear_library(&self) -> Result<(), DbError> {
        self.connection.execute("DELETE FROM decks", [])?;
        Ok(())
    }

    /// Number of decks in the library.
    pub fn deck_count(&self) -> Result<u32, DbError> {
        Ok(self
            .connection
            .query_row("SELECT COUNT(*) FROM decks", [], |row| row.get(0))?)
    }
}

/// Every slide's text, one slide per paragraph, for searching.
fn lyrics_of(slides: &[Slide]) -> String {
    slides
        .iter()
        .map(Slide::text)
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn unix_time() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

#[cfg(test)]
#[path = "../../tests/unit/library/decks.rs"]
mod tests;
