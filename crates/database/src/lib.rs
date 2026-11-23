//! # OpenPresenter database
//!
//! The app's one local SQLite database, `openpresenter.db` (ADR-0008). It
//! holds the song library, its categories, the display setup and user
//! settings.
//!
//! ## Boundaries
//!
//! - Both apps open the database, but **each table has one app that writes
//!   it**: the output engine writes [`Database::add_display`] /
//!   [`Database::remove_display`]; the operator writes the library and the
//!   settings. The database is storage, never a way for one app to tell the
//!   other what to do (that's the protocol's job).
//! - No UI and no rendering. Queries are fast (milliseconds for thousands of
//!   songs), but callers in the output engine must never run them on a path
//!   that draws frames.
//!
//! ## Schema
//!
//! Version 3, stored in `PRAGMA user_version`. A newer version is refused
//! rather than misread. Slides are stored as JSON so the database stays
//! readable with ordinary SQLite tools.
//!
//! - 1: the first library (ADR-0008).
//! - 2: songs have a slide size, and slides are styled text boxes
//!   (ADR-0009).
//! - 3: slides are lists of elements: text boxes and rectangles (ADR-0010).
//!
//! Upgrading from an older version **empties the songs table**: before 1.0
//! old song data isn't converted. Displays, settings and categories stay.

use model::{LibrarySong, Slide, SlideSize, title_key};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// File name of the database inside the settings folder.
pub const FILE_NAME: &str = "openpresenter.db";

/// The schema version this build creates and understands.
pub const SCHEMA_VERSION: u32 = 3;

/// How long to wait for the other app to finish writing before giving up.
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

/// Problems with the database.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// The OS settings folder couldn't be determined (for example `HOME`
    /// isn't set).
    #[error("could not find the settings folder (is HOME set?)")]
    NoSettingsFolder,
    /// The settings folder couldn't be created.
    #[error("could not create {}: {source}", path.display())]
    Folder {
        /// The folder.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// SQLite reported an error.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The database was made by a newer OpenPresenter.
    #[error(
        "the database was made by a newer OpenPresenter (schema version {0}); this version \
         understands version {SCHEMA_VERSION}. Please update OpenPresenter"
    )]
    NewerSchema(u32),
    /// A stored song's slides couldn't be read.
    #[error("a song's slides are damaged: {0}")]
    Slides(#[from] serde_json::Error),
    /// A category name or song title was empty.
    #[error("the name can't be empty")]
    EmptyName,
    /// Another song already has this title.
    #[error("there is already a song called “{0}” in the library")]
    TitleTaken(String),
}

/// Where the database lives on this OS: the OpenPresenter settings folder.
pub fn default_path() -> Result<PathBuf, DbError> {
    settings_folder()
        .map(|folder| folder.join(FILE_NAME))
        .ok_or(DbError::NoSettingsFolder)
}

#[cfg(target_os = "macos")]
fn settings_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(PathBuf::from(home).join("Library/Application Support/OpenPresenter"))
}

#[cfg(target_os = "windows")]
fn settings_folder() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(app_data).join("OpenPresenter"))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn settings_folder() -> Option<PathBuf> {
    // XDG Base Directory spec: XDG_CONFIG_HOME if set and absolute, else
    // ~/.config.
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
            Some(PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("openpresenter"))
}

/// A song's row id.
pub type SongId = i64;

/// A category's row id.
pub type CategoryId = i64;

/// A category, with how many songs it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    /// Row id.
    pub id: CategoryId,
    /// Name.
    pub name: String,
    /// Number of songs in it.
    pub song_count: u32,
}

/// One row of a song list or search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongSummary {
    /// Row id.
    pub id: SongId,
    /// Title.
    pub title: String,
    /// Category name, if any.
    pub category: Option<String>,
}

/// Which songs to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryFilter {
    /// Every song, including those with no category.
    All,
    /// Songs in one category.
    Category(CategoryId),
}

/// What to do when a song with the same title (see [`title_key`]) already
/// exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnSameTitle {
    /// Replace the existing song, keeping its place.
    Overwrite,
    /// Save the new song as "Title (2)" (or the next free number).
    KeepBoth,
    /// Leave the existing song and don't add the new one.
    Skip,
}

/// What [`Database::add_song`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// Saved as a new song (possibly under a numbered title).
    New(SongId),
    /// Replaced the existing song.
    Overwrote(SongId),
    /// Nothing changed (same title, [`OnSameTitle::Skip`]).
    Skipped,
}

/// The display setup: which displays are on which screen (ADR-0004).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplaySetup {
    /// (display label, screen name), in the order they were added.
    pub displays: Vec<(String, String)>,
}

impl DisplaySetup {
    /// The screen a display is on, if it's added.
    pub fn screen_of(&self, label: &str) -> Option<&str> {
        self.displays
            .iter()
            .find(|(display, _)| display == label)
            .map(|(_, screen)| screen.as_str())
    }

    /// Labels of every added display, in order.
    pub fn labels(&self) -> Vec<String> {
        self.displays
            .iter()
            .map(|(label, _)| label.clone())
            .collect()
    }
}

/// An open connection to the database.
pub struct Database {
    connection: Connection,
}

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

    /// Creates the tables, or upgrades older ones, inside one transaction.
    fn migrate(&self) -> Result<(), DbError> {
        let version: u32 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(DbError::NewerSchema(version));
        }
        if version == 0 {
            self.create_version_1()?;
        }
        if version < 2 {
            self.upgrade_to_version_2()?;
        }
        if version < 3 {
            self.upgrade_to_version_3()?;
        }
        Ok(())
    }

    /// The first schema, for a brand-new database (version 0).
    fn create_version_1(&self) -> Result<(), DbError> {
        self.connection.execute_batch(
            "BEGIN;
             CREATE TABLE settings (
                 key   TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE displays (
                 label  TEXT PRIMARY KEY,
                 screen TEXT NOT NULL
             );
             CREATE TABLE categories (
                 id   INTEGER PRIMARY KEY,
                 name TEXT NOT NULL UNIQUE COLLATE NOCASE
             );
             CREATE TABLE songs (
                 id          INTEGER PRIMARY KEY,
                 title       TEXT NOT NULL,
                 title_key   TEXT NOT NULL UNIQUE,
                 category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
                 slides      TEXT NOT NULL,
                 lyrics      TEXT NOT NULL,
                 modified    INTEGER NOT NULL
             );
             CREATE INDEX songs_by_category ON songs(category_id);
             CREATE VIRTUAL TABLE songs_search USING fts5(
                 title, lyrics,
                 content = 'songs', content_rowid = 'id',
                 tokenize = 'unicode61 remove_diacritics 2'
             );
             CREATE TRIGGER songs_added AFTER INSERT ON songs BEGIN
                 INSERT INTO songs_search(rowid, title, lyrics)
                 VALUES (new.id, new.title, new.lyrics);
             END;
             CREATE TRIGGER songs_removed AFTER DELETE ON songs BEGIN
                 INSERT INTO songs_search(songs_search, rowid, title, lyrics)
                 VALUES ('delete', old.id, old.title, old.lyrics);
             END;
             CREATE TRIGGER songs_changed AFTER UPDATE ON songs BEGIN
                 INSERT INTO songs_search(songs_search, rowid, title, lyrics)
                 VALUES ('delete', old.id, old.title, old.lyrics);
                 INSERT INTO songs_search(rowid, title, lyrics)
                 VALUES (new.id, new.title, new.lyrics);
             END;
             PRAGMA user_version = 1;
             COMMIT;",
        )?;
        Ok(())
    }

    /// Version 3: slides are lists of elements. Songs saved in the version 2
    /// slide format are removed rather than converted (before 1.0).
    fn upgrade_to_version_3(&self) -> Result<(), DbError> {
        self.remove_old_songs()?;
        self.connection
            .execute_batch("BEGIN; DELETE FROM songs; PRAGMA user_version = 3; COMMIT;")?;
        Ok(())
    }

    /// Logs how many songs an upgrade is about to remove.
    fn remove_old_songs(&self) -> Result<(), DbError> {
        let removed = self
            .connection
            .query_row("SELECT COUNT(*) FROM songs", [], |row| row.get::<_, i64>(0))?;
        if removed > 0 {
            tracing::warn!(
                removed,
                "library songs from an older test version were removed"
            );
        }
        Ok(())
    }

    /// Version 2: a slide size per song. Old songs are removed rather than
    /// converted (no old data is kept before 1.0, ADR-0009).
    fn upgrade_to_version_2(&self) -> Result<(), DbError> {
        self.remove_old_songs()?;
        self.connection.execute_batch(
            "BEGIN;
             DELETE FROM songs;
             ALTER TABLE songs ADD COLUMN slide_width INTEGER NOT NULL DEFAULT 1920;
             ALTER TABLE songs ADD COLUMN slide_height INTEGER NOT NULL DEFAULT 1080;
             PRAGMA user_version = 2;
             COMMIT;",
        )?;
        Ok(())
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

    // ---------------------------------------------------------------------
    // Settings (written by the operator)
    // ---------------------------------------------------------------------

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

    // ---------------------------------------------------------------------
    // Displays (written by the output engine)
    // ---------------------------------------------------------------------

    /// The saved display setup.
    pub fn display_setup(&self) -> Result<DisplaySetup, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT label, screen FROM displays ORDER BY rowid")?;
        let displays = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<(String, String)>, _>>()?;
        Ok(DisplaySetup { displays })
    }

    /// Adds a display to a screen (or moves it there).
    pub fn add_display(&self, label: &str, screen: &str) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO displays(label, screen) VALUES (?1, ?2)
             ON CONFLICT(label) DO UPDATE SET screen = excluded.screen",
            [label, screen],
        )?;
        Ok(())
    }

    /// Removes a display. Returns false if it wasn't added.
    pub fn remove_display(&self, label: &str) -> Result<bool, DbError> {
        Ok(self
            .connection
            .execute("DELETE FROM displays WHERE label = ?1", [label])?
            > 0)
    }

    // ---------------------------------------------------------------------
    // Categories (written by the operator)
    // ---------------------------------------------------------------------

    /// Every category, by name, with its song count.
    pub fn categories(&self) -> Result<Vec<Category>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT categories.id, categories.name, COUNT(songs.id)
             FROM categories LEFT JOIN songs ON songs.category_id = categories.id
             GROUP BY categories.id
             ORDER BY categories.name COLLATE NOCASE",
        )?;
        let categories = statement
            .query_map([], |row| {
                Ok(Category {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    song_count: row.get(2)?,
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

    /// Deletes a category. Its songs stay, with no category.
    pub fn delete_category(&self, id: CategoryId) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM categories WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Songs (written by the operator)
    // ---------------------------------------------------------------------

    /// The song whose title counts as the same as `title`, if any.
    pub fn song_with_title(&self, title: &str) -> Result<Option<SongId>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT id FROM songs WHERE title_key = ?1",
                [title_key(title)],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Adds a song (creating its category if needed). `on_same_title` says
    /// what to do if a song with the same title already exists.
    pub fn add_song(
        &self,
        song: &LibrarySong,
        on_same_title: OnSameTitle,
    ) -> Result<Added, DbError> {
        let category_id = match &song.category {
            Some(name) if !name.trim().is_empty() => Some(self.category_named(name)?),
            _ => None,
        };
        let slides = serde_json::to_string(&song.slides)?;
        let lyrics = lyrics_of(&song.slides);
        let now = unix_time();

        let mut title = song.title.trim().to_string();
        if let Some(existing) = self.song_with_title(&title)? {
            match on_same_title {
                OnSameTitle::Skip => return Ok(Added::Skipped),
                OnSameTitle::Overwrite => {
                    self.connection.execute(
                        "UPDATE songs SET title = ?1, category_id = ?2, slides = ?3,
                                lyrics = ?4, modified = ?5, slide_width = ?6,
                                slide_height = ?7
                         WHERE id = ?8",
                        params![
                            title,
                            category_id,
                            slides,
                            lyrics,
                            now,
                            song.slide_size.width,
                            song.slide_size.height,
                            existing
                        ],
                    )?;
                    return Ok(Added::Overwrote(existing));
                }
                OnSameTitle::KeepBoth => title = self.free_numbered_title(&title)?,
            }
        }
        self.connection.execute(
            "INSERT INTO songs(title, title_key, category_id, slides, lyrics, modified,
                               slide_width, slide_height)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                title,
                title_key(&title),
                category_id,
                slides,
                lyrics,
                now,
                song.slide_size.width,
                song.slide_size.height
            ],
        )?;
        Ok(Added::New(self.connection.last_insert_rowid()))
    }

    /// "Title (2)", or the next number that's free.
    fn free_numbered_title(&self, title: &str) -> Result<String, DbError> {
        for number in 2.. {
            let candidate = format!("{title} ({number})");
            if self.song_with_title(&candidate)?.is_none() {
                return Ok(candidate);
            }
        }
        unreachable!("an unbounded range always finds a free number")
    }

    /// One song, if it exists.
    pub fn song(&self, id: SongId) -> Result<Option<LibrarySong>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT songs.title, categories.name, songs.slides,
                        songs.slide_width, songs.slide_height
                 FROM songs LEFT JOIN categories ON categories.id = songs.category_id
                 WHERE songs.id = ?1",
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
                    ))
                },
            )
            .optional()?;
        let Some((title, category, slides, slide_size)) = row else {
            return Ok(None);
        };
        Ok(Some(LibrarySong {
            title,
            category,
            slide_size,
            slides: serde_json::from_str::<Vec<Slide>>(&slides)?,
        }))
    }

    /// Saves edited slides (and their slide size) of a song (the slide
    /// editor saves library songs directly, ADR-0009).
    pub fn save_song_slides(
        &self,
        id: SongId,
        slide_size: SlideSize,
        slides: &[Slide],
    ) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE songs SET slides = ?1, lyrics = ?2, slide_width = ?3, slide_height = ?4,
                              modified = ?5
             WHERE id = ?6",
            params![
                serde_json::to_string(slides)?,
                lyrics_of(slides),
                slide_size.width,
                slide_size.height,
                unix_time(),
                id
            ],
        )?;
        Ok(())
    }

    /// Renames a song. Fails with [`DbError::TitleTaken`] if another song
    /// already has a title that counts as the same (ignoring capitals and
    /// extra spaces), and with [`DbError::EmptyName`] for an empty title.
    pub fn rename_song(&self, id: SongId, title: &str) -> Result<(), DbError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(DbError::EmptyName);
        }
        if self
            .song_with_title(title)?
            .is_some_and(|existing| existing != id)
        {
            return Err(DbError::TitleTaken(title.to_string()));
        }
        self.connection.execute(
            "UPDATE songs SET title = ?1, title_key = ?2, modified = ?3 WHERE id = ?4",
            params![title, title_key(title), unix_time(), id],
        )?;
        Ok(())
    }

    /// Moves a song to a category, or to no category with `None`.
    pub fn set_song_category(
        &self,
        id: SongId,
        category: Option<CategoryId>,
    ) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE songs SET category_id = ?1, modified = ?2 WHERE id = ?3",
            params![category, unix_time(), id],
        )?;
        Ok(())
    }

    /// Deletes a song from the library.
    pub fn delete_song(&self, id: SongId) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM songs WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Deletes every song. Categories stay, empty.
    pub fn clear_library(&self) -> Result<(), DbError> {
        self.connection.execute("DELETE FROM songs", [])?;
        Ok(())
    }

    /// Number of songs in the library.
    pub fn song_count(&self) -> Result<u32, DbError> {
        Ok(self
            .connection
            .query_row("SELECT COUNT(*) FROM songs", [], |row| row.get(0))?)
    }

    /// Songs matching `query` in `filter`. Each word typed is matched as the
    /// start of a word in the title or lyrics ("amaz gra" finds "Amazing
    /// Grace"), with title matches first. An empty query lists every song
    /// in `filter` by title.
    pub fn search(&self, query: &str, filter: CategoryFilter) -> Result<Vec<SongSummary>, DbError> {
        let (filter_sql, filter_id) = match filter {
            CategoryFilter::All => ("1", None),
            CategoryFilter::Category(id) => ("songs.category_id = ?2", Some(id)),
        };
        let words = search_terms(query);
        let sql = if words.is_empty() {
            format!(
                "SELECT songs.id, songs.title, categories.name
                 FROM songs LEFT JOIN categories ON categories.id = songs.category_id
                 WHERE ?1 = ?1 AND {filter_sql}
                 ORDER BY songs.title COLLATE NOCASE"
            )
        } else {
            format!(
                "SELECT songs.id, songs.title, categories.name
                 FROM songs_search
                 JOIN songs ON songs.id = songs_search.rowid
                 LEFT JOIN categories ON categories.id = songs.category_id
                 WHERE songs_search MATCH ?1 AND {filter_sql}
                 ORDER BY bm25(songs_search, 10.0, 1.0), songs.title COLLATE NOCASE"
            )
        };
        let mut statement = self.connection.prepare(&sql)?;
        let map = |row: &rusqlite::Row<'_>| {
            Ok(SongSummary {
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
        let mut songs = Vec::new();
        for summary in self.search("", CategoryFilter::All)? {
            if let Some(song) = self.song(summary.id)? {
                songs.push(song);
            }
        }
        Ok(model::Library { categories, songs })
    }

    /// Runs `work` in one transaction: all of it is saved, or none of it.
    /// Used for imports, which add many songs.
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

/// Every slide's text, one slide per paragraph, for searching.
fn lyrics_of(slides: &[Slide]) -> String {
    slides
        .iter()
        .map(Slide::text)
        .collect::<Vec<_>>()
        .join("\n\n")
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

fn unix_time() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, category: Option<&str>, lyrics: &[&str]) -> LibrarySong {
        LibrarySong {
            title: title.into(),
            category: category.map(str::to_string),
            slide_size: SlideSize::default(),
            slides: lyrics
                .iter()
                .map(|text| Slide::from_text(*text, SlideSize::default()))
                .collect(),
        }
    }

    fn titles(results: &[SongSummary]) -> Vec<&str> {
        results.iter().map(|song| song.title.as_str()).collect()
    }

    fn database() -> Database {
        Database::open_in_memory().expect("opens")
    }

    #[test]
    fn full_text_search_is_available() {
        // The bundled SQLite must include FTS5 (ADR-0008).
        let database = database();
        let options: Vec<String> = database
            .connection
            .prepare("PRAGMA compile_options")
            .expect("prepares")
            .query_map([], |row| row.get(0))
            .expect("queries")
            .collect::<Result<_, _>>()
            .expect("reads");
        assert!(
            options.iter().any(|option| option == "ENABLE_FTS5"),
            "{options:?}"
        );
    }

    #[test]
    fn songs_round_trip_with_their_category() {
        let database = database();
        let original = song(
            "Amazing Grace",
            Some("Hymns"),
            &["Amazing grace", "Was blind"],
        );
        let Added::New(id) = database
            .add_song(&original, OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        assert_eq!(database.song(id).expect("reads"), Some(original));
        assert_eq!(database.song_count().expect("counts"), 1);
    }

    #[test]
    fn same_titles_ignore_case_and_spaces() {
        let database = database();
        database
            .add_song(&song("Amazing Grace", None, &["v1"]), OnSameTitle::Skip)
            .expect("adds");
        assert!(
            database
                .song_with_title("  amazing   GRACE ")
                .expect("looks up")
                .is_some()
        );
        assert_eq!(
            database
                .add_song(&song("amazing grace", None, &["v2"]), OnSameTitle::Skip)
                .expect("adds"),
            Added::Skipped
        );
    }

    #[test]
    fn overwrite_replaces_in_place() {
        let database = database();
        let Added::New(id) = database
            .add_song(&song("Song", None, &["old"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        assert_eq!(
            database
                .add_song(&song("Song", Some("New"), &["new"]), OnSameTitle::Overwrite)
                .expect("adds"),
            Added::Overwrote(id)
        );
        let stored = database.song(id).expect("reads").expect("exists");
        assert_eq!(
            stored.slides,
            vec![Slide::from_text("new", SlideSize::default())]
        );
        assert_eq!(stored.category.as_deref(), Some("New"));
        assert_eq!(database.song_count().expect("counts"), 1);
    }

    #[test]
    fn keep_both_numbers_the_new_song() {
        let database = database();
        for _ in 0..3 {
            database
                .add_song(&song("Song", None, &["x"]), OnSameTitle::KeepBoth)
                .expect("adds");
        }
        let all = database.search("", CategoryFilter::All).expect("lists");
        assert_eq!(titles(&all), ["Song", "Song (2)", "Song (3)"]);
    }

    #[test]
    fn search_matches_word_starts_in_titles_and_lyrics_titles_first() {
        let database = database();
        for (title, lyrics) in [
            ("Amazing Grace", "how sweet the sound"),
            ("How Great Thou Art", "o lord my god"),
            ("Graceful", "nothing amazing here"),
        ] {
            database
                .add_song(&song(title, None, &[lyrics]), OnSameTitle::Skip)
                .expect("adds");
        }
        let found = database
            .search("amaz", CategoryFilter::All)
            .expect("searches");
        assert_eq!(
            titles(&found),
            ["Amazing Grace", "Graceful"],
            "title match first"
        );
        let found = database
            .search("amaz gra", CategoryFilter::All)
            .expect("searches");
        assert_eq!(titles(&found)[0], "Amazing Grace");
        let found = database
            .search("sweet sound", CategoryFilter::All)
            .expect("searches");
        assert_eq!(titles(&found), ["Amazing Grace"]);
        assert!(
            database
                .search("zzz", CategoryFilter::All)
                .expect("searches")
                .is_empty()
        );
    }

    #[test]
    fn search_survives_punctuation_and_fts_syntax() {
        let database = database();
        database
            .add_song(
                &song("It's Well", None, &["peace like a river"]),
                OnSameTitle::Skip,
            )
            .expect("adds");
        for query in ["it's", "\"", "AND OR NOT", "*", "peace -river", "(well"] {
            database
                .search(query, CategoryFilter::All)
                .unwrap_or_else(|error| panic!("{query:?}: {error}"));
        }
        assert_eq!(
            titles(
                &database
                    .search("it's", CategoryFilter::All)
                    .expect("searches")
            ),
            ["It's Well"]
        );
    }

    #[test]
    fn categories_filter_and_deleting_one_keeps_its_songs() {
        let database = database();
        database
            .add_song(&song("Hymn", Some("Hymns"), &["a"]), OnSameTitle::Skip)
            .expect("adds");
        database
            .add_song(&song("Loose", None, &["b"]), OnSameTitle::Skip)
            .expect("adds");
        let hymns = database
            .category_named("hymns")
            .expect("finds, ignoring case");
        let categories = database.categories().expect("lists");
        assert_eq!(categories.len(), 1);
        assert_eq!(categories[0].song_count, 1);

        assert_eq!(
            titles(
                &database
                    .search("", CategoryFilter::Category(hymns))
                    .expect("lists")
            ),
            ["Hymn"]
        );
        assert_eq!(
            titles(&database.search("", CategoryFilter::All).expect("lists")),
            ["Hymn", "Loose"]
        );

        database.delete_category(hymns).expect("deletes");
        assert_eq!(database.song_count().expect("counts"), 2, "songs stay");
        assert!(
            database
                .song(1)
                .expect("reads")
                .is_some_and(|song| song.category.is_none())
        );
    }

    #[test]
    fn rename_category_and_reject_empty_names() {
        let database = database();
        let id = database.category_named("Hymns").expect("creates");
        database.rename_category(id, "Old Hymns").expect("renames");
        assert_eq!(database.categories().expect("lists")[0].name, "Old Hymns");
        assert!(matches!(
            database.category_named("  "),
            Err(DbError::EmptyName)
        ));
    }

    #[test]
    fn clear_deletes_songs_but_keeps_categories() {
        let database = database();
        database
            .add_song(&song("Hymn", Some("Hymns"), &["a"]), OnSameTitle::Skip)
            .expect("adds");
        database.clear_library().expect("clears");
        assert_eq!(database.song_count().expect("counts"), 0);
        assert!(
            database
                .search("a", CategoryFilter::All)
                .expect("searches")
                .is_empty()
        );
        assert_eq!(database.categories().expect("lists").len(), 1);
    }

    #[test]
    fn export_contains_every_category_and_song() {
        let database = database();
        database.category_named("Empty").expect("creates");
        let hymn = song("Hymn", Some("Hymns"), &["a"]);
        database.add_song(&hymn, OnSameTitle::Skip).expect("adds");
        let library = database.export_library().expect("exports");
        assert_eq!(library.categories, ["Empty", "Hymns"]);
        assert_eq!(library.songs, vec![hymn]);
    }

    #[test]
    fn a_failed_transaction_saves_nothing() {
        let database = database();
        let result = database.in_transaction(|database| {
            database.add_song(&song("A", None, &["a"]), OnSameTitle::Skip)?;
            Err::<(), _>(DbError::EmptyName)
        });
        assert!(result.is_err());
        assert_eq!(database.song_count().expect("counts"), 0);
    }

    #[test]
    fn settings_and_displays() {
        let database = database();
        assert_eq!(database.setting("sidebar").expect("reads"), None);
        database.set_setting("sidebar", "open").expect("saves");
        database.set_setting("sidebar", "closed").expect("saves");
        assert_eq!(
            database.setting("sidebar").expect("reads").as_deref(),
            Some("closed")
        );

        database.add_display("PJ", "Audience").expect("adds");
        database.add_display("TV", "Audience").expect("adds");
        let setup = database.display_setup().expect("reads");
        assert_eq!(setup.labels(), ["PJ", "TV"]);
        assert_eq!(setup.screen_of("TV"), Some("Audience"));
        assert!(database.remove_display("PJ").expect("removes"));
        assert!(!database.remove_display("PJ").expect("removes"));
    }

    /// Builds a 1,000-song library and times searches (Phase 4: "search
    /// results update as you type with no visible lag"). Run by hand:
    /// `OPENPRESENTER_BENCH_DB=/path/to/openpresenter.db cargo test -p
    /// database --release -- --ignored --nocapture benchmark`.
    #[test]
    #[ignore = "benchmark; run by hand"]
    fn benchmark_a_thousand_songs() {
        let path = std::env::var_os("OPENPRESENTER_BENCH_DB")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("openpresenter-bench.db"));
        let _ = std::fs::remove_file(&path);
        let database = Database::open(&path).expect("opens");
        let words = [
            "grace",
            "glory",
            "holy",
            "lord",
            "praise",
            "amazing",
            "mercy",
            "love",
            "light",
            "king",
            "faithful",
            "hallelujah",
            "savior",
            "shepherd",
            "river",
            "mountain",
            "cross",
            "hope",
            "peace",
            "joy",
            "song",
            "heart",
            "soul",
            "forever",
            "great",
            "wonderful",
        ];
        let categories = [
            "Hymns",
            "Contemporary",
            "Christmas",
            "Communion",
            "Pastor notes",
        ];
        let started = std::time::Instant::now();
        database
            .in_transaction(|database| {
                for number in 0..1000_usize {
                    let word = |offset: usize| words[(number * 7 + offset * 13) % words.len()];
                    let title = format!("{} {} {number}", word(0), word(1));
                    let slides = (0..6)
                        .map(|slide| {
                            Slide::from_text(
                                (0..4)
                                    .map(|line| {
                                        format!(
                                            "{} {} {} {}",
                                            word(slide + line),
                                            word(slide * 3 + line),
                                            word(line + 5),
                                            word(slide + 9)
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                                SlideSize::default(),
                            )
                        })
                        .collect();
                    database.add_song(
                        &LibrarySong {
                            title,
                            category: Some(categories[number % categories.len()].to_string()),
                            slide_size: SlideSize::default(),
                            slides,
                        },
                        OnSameTitle::KeepBoth,
                    )?;
                }
                Ok(())
            })
            .expect("fills");
        println!("filled 1000 songs in {:?}", started.elapsed());
        let started = std::time::Instant::now();
        let reopened = Database::open(&path).expect("reopens");
        println!("opened in {:?}", started.elapsed());
        for query in ["", "g", "gr", "gra", "grace", "grace glo", "holy river 7"] {
            let started = std::time::Instant::now();
            let results = reopened
                .search(query, CategoryFilter::All)
                .expect("searches");
            println!(
                "search {query:?}: {} results in {:?}",
                results.len(),
                started.elapsed()
            );
        }
        println!("database at {}", path.display());
    }

    #[test]
    fn a_newer_schema_is_refused_and_changes_by_others_are_noticed() {
        let folder = std::env::temp_dir().join(format!("op-db-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join(FILE_NAME);

        let output = Database::open(&path).expect("opens");
        let operator = Database::open(&path).expect("opens a second connection");
        let before = output.data_version().expect("reads");
        operator.add_display("PJ", "Audience").expect("writes");
        assert_ne!(
            output.data_version().expect("reads"),
            before,
            "other app's change seen"
        );
        assert_eq!(output.display_setup().expect("reads").labels(), ["PJ"]);
        drop((output, operator));

        let raw = Connection::open(&path).expect("opens raw");
        raw.execute_batch("PRAGMA user_version = 99")
            .expect("bumps");
        drop(raw);
        assert!(matches!(
            Database::open(&path),
            Err(DbError::NewerSchema(99))
        ));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn edited_slides_are_saved_and_searchable() {
        let database = database();
        let Added::New(id) = database
            .add_song(&song("Song", None, &["old words"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        let mut slide = Slide::from_text("brand new words", SlideSize::STANDARD);
        if let model::Element::Text(text_box) = &mut slide.elements[0] {
            text_box.style.weight = 700;
        }
        database
            .save_song_slides(id, SlideSize::STANDARD, std::slice::from_ref(&slide))
            .expect("saves");
        let stored = database.song(id).expect("reads").expect("exists");
        assert_eq!(stored.slide_size, SlideSize::STANDARD);
        assert_eq!(stored.slides, vec![slide]);
        assert_eq!(
            titles(
                &database
                    .search("brand", CategoryFilter::All)
                    .expect("searches")
            ),
            ["Song"]
        );
        assert!(
            database
                .search("old", CategoryFilter::All)
                .expect("searches")
                .is_empty()
        );
    }

    #[test]
    fn upgrading_from_an_older_version_empties_the_songs_only() {
        let folder = std::env::temp_dir().join(format!("opdb-upgrade-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let path = folder.join(FILE_NAME);
        {
            let database = Database::open(&path).expect("opens");
            database.add_display("PJ", "Audience").expect("writes");
            database.set_setting("key", "value").expect("writes");
            database.category_named("Hymns").expect("writes");
            database
                .add_song(&song("Song", Some("Hymns"), &["words"]), OnSameTitle::Skip)
                .expect("adds");
        }
        // Make it look like a version 1 database again.
        let raw = Connection::open(&path).expect("opens raw");
        raw.execute_batch(
            "ALTER TABLE songs DROP COLUMN slide_width;
             ALTER TABLE songs DROP COLUMN slide_height;
             PRAGMA user_version = 1;",
        )
        .expect("downgrades");
        drop(raw);

        let database = Database::open(&path).expect("upgrades");
        assert_eq!(database.song_count().expect("counts"), 0);
        assert_eq!(database.display_setup().expect("reads").labels(), ["PJ"]);
        assert_eq!(
            database.setting("key").expect("reads").as_deref(),
            Some("value")
        );
        assert_eq!(database.categories().expect("reads")[0].name, "Hymns");
        drop(database);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn songs_can_be_renamed_but_not_to_a_taken_title() {
        let database = database();
        let Added::New(first) = database
            .add_song(&song("First", None, &["a"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        database
            .add_song(&song("Second", None, &["b"]), OnSameTitle::Skip)
            .expect("adds");
        database.rename_song(first, "  Renamed ").expect("renames");
        assert_eq!(
            database.song(first).expect("reads").expect("exists").title,
            "Renamed"
        );
        assert!(database.song_with_title("renamed").expect("reads") == Some(first));
        // Changing only the capitals of its own title is fine.
        database.rename_song(first, "RENAMED").expect("renames");
        assert!(matches!(
            database.rename_song(first, "second"),
            Err(DbError::TitleTaken(_))
        ));
        assert!(matches!(
            database.rename_song(first, "  "),
            Err(DbError::EmptyName)
        ));
    }
}
