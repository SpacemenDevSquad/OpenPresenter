//! # OpenPresenter database
//!
//! The app's one local SQLite database, `openpresenter.db` (ADR-0008). It
//! holds the deck library, its categories, the display setup and user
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
//!   decks), but callers in the output engine must never run them on a path
//!   that draws frames.
//!
//! ## Schema
//!
//! Version 21, stored in `PRAGMA user_version`. A newer version is refused
//! rather than misread. Slides are stored as JSON so the database stays
//! readable with ordinary SQLite tools.
//!
//! - 1: the first library of songs (ADR-0008).
//! - 2: songs have a slide size, and slides are styled text boxes
//!   (ADR-0009).
//! - 3: slides are lists of elements: text boxes and rectangles (ADR-0010).
//! - 4: songs are called decks: the `songs` tables become `decks` tables,
//!   keeping every row.
//! - 5: decks have a fade time (ADR-0013); existing decks get none (the
//!   default).
//! - 6: decks have an author, copyright and CCLI number (ADR-0016);
//!   existing decks get none.
//! - 7: pictures (ADR-0023): an `images` table (written by the operator,
//!   read by the output engine) and `deck_images`, which pictures each
//!   library deck uses, so unused pictures can be removed.
//! - 8: props (ADR-0024): a `props` table (written by the operator) and
//!   `prop_images`, which pictures each prop uses, so they are kept.
//! - 9: themes (ADR-0025): `themes` and `theme_images`, like props;
//!   `prop_images.prop_id` is renamed `design_id` to match.
//! - 10: screens (ADR-0034): `screens` and `screen_images`, like themes,
//!   and `display_screens`, the screen each display uses (written by the
//!   operator; a display without a row uses the default look).
//! - 11: screens have a Hide slide setting (ADR-0035).
//! - 12: screens can override the fade time (ADR-0036).
//! - 13: videos (ADR-0037): a `media` table (the files are in the media
//!   folder, [`media_folder`]). The `*_images` tables list every file a
//!   deck or design uses, pictures and videos alike.
//! - 14: `media.source`, the fingerprint of the file a video was made from
//!   (ADR-0037; since 15 the same as its id).
//! - 15: `media.state`: converting, converted or original (ADR-0039).
//! - 16: `media.name`, the file a video was added from, and
//!   `media.poster`, the picture (in `images`) the editor shows for it
//!   (ADR-0044).
//! - 17: macros (ADR-0065): a `macros` table, written by the operator, each
//!   with its name, its place in the list and its blocks (JSON).
//! - 18: macros have a symbol and can be pinned (ADR-0067).
//! - 19: the first sample blocks are replaced by blocks that run
//!   (ADR-0068): every macro's blocks are cleared (before 1.0, old data
//!   isn't converted); names, symbols and pins stay.
//! - 20: props have a fade time (`props.fade_ms`, ADR-0069).
//! - 21: screens choose which kinds of the slide's elements Hide slide
//!   content leaves out (`screens.hidden_kinds`, ADR-0072).
//! - 22: macros can have a hotkey (`macros.hotkey`, ADR-0074).
//!
//! Upgrading from version 1 or 2 **empties the songs table**: before 1.0 old
//! slide data isn't converted. Displays, settings and categories stay.

use model::{
    DeckInfo, Design, ImageId, ImageKind, LibraryDeck, MediaId, Slide, SlideSize, StoredImage,
    StoredMedia, title_key,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// File name of the database inside the settings folder.
pub const FILE_NAME: &str = "openpresenter.db";

/// The schema version this build creates and understands.
pub const SCHEMA_VERSION: u32 = 22;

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
    /// A stored deck's slides couldn't be read.
    #[error("a deck's slides are damaged: {0}")]
    Slides(#[from] serde_json::Error),
    /// A category name or deck title was empty.
    #[error("the name can't be empty")]
    EmptyName,
    /// Another deck already has this title.
    #[error("there is already a deck called “{0}” in the library")]
    TitleTaken(String),
}

/// Where the database lives on this OS: the OpenPresenter settings folder.
pub fn default_path() -> Result<PathBuf, DbError> {
    settings_folder()
        .map(|folder| folder.join(FILE_NAME))
        .ok_or(DbError::NoSettingsFolder)
}

/// The media folder (ADR-0037): video files, each once, named by
/// fingerprint, next to the database. Both apps read it; the operator
/// writes it.
pub fn media_folder() -> Result<PathBuf, DbError> {
    settings_folder()
        .map(|folder| folder.join("media"))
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

/// A deck's row id.
pub type DeckId = i64;

/// A design's row id (in its kind's table).
pub type DesignId = i64;

/// A macro's row id (ADR-0065).
pub type MacroId = i64;

/// The kinds of one-slide designs the Overlays tab makes, each in its own
/// table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesignKind {
    /// Props (ADR-0024).
    Prop,
    /// Themes (ADR-0025).
    Theme,
    /// Screens (ADR-0034).
    Screen,
}

impl DesignKind {
    fn table(self) -> &'static str {
        match self {
            Self::Prop => "props",
            Self::Theme => "themes",
            Self::Screen => "screens",
        }
    }

    /// What to read for a design's Hide slide setting: only screens have
    /// it (ADR-0035).
    fn hide_slide_column(self) -> &'static str {
        match self {
            Self::Screen => "hide_slide",
            Self::Prop | Self::Theme => "0",
        }
    }

    /// What to read for which kinds of the slide's elements a screen's
    /// Hide slide content leaves out (ADR-0072): only screens have it.
    fn hidden_kinds_column(self) -> &'static str {
        match self {
            Self::Screen => "hidden_kinds",
            Self::Prop | Self::Theme => "15",
        }
    }

    /// What to read for a design's fade time: a screen's override
    /// (ADR-0036) or a prop's fade on and off (ADR-0069); themes have none.
    fn fade_column(self) -> &'static str {
        match self {
            Self::Screen | Self::Prop => "fade_ms",
            Self::Theme => "NULL",
        }
    }

    fn images_table(self) -> &'static str {
        match self {
            Self::Prop => "prop_images",
            Self::Theme => "theme_images",
            Self::Screen => "screen_images",
        }
    }
}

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

/// Which decks to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryFilter {
    /// Every deck, including those with no category.
    All,
    /// Decks in one category.
    Category(CategoryId),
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
        if version < 4 {
            self.upgrade_to_version_4()?;
        }
        if version < 5 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE decks ADD COLUMN fade_ms INTEGER;
                 PRAGMA user_version = 5;
                 COMMIT;",
            )?;
        }
        if version < 6 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE decks ADD COLUMN author TEXT NOT NULL DEFAULT '';
                 ALTER TABLE decks ADD COLUMN copyright TEXT NOT NULL DEFAULT '';
                 ALTER TABLE decks ADD COLUMN ccli_number INTEGER;
                 PRAGMA user_version = 6;
                 COMMIT;",
            )?;
        }
        if version < 7 {
            self.connection.execute_batch(
                "BEGIN;
                 CREATE TABLE images (
                     id TEXT PRIMARY KEY,
                     kind TEXT NOT NULL,
                     width INTEGER NOT NULL,
                     height INTEGER NOT NULL,
                     data BLOB NOT NULL
                 );
                 CREATE TABLE deck_images (
                     deck_id INTEGER NOT NULL REFERENCES decks(id) ON DELETE CASCADE,
                     image_id TEXT NOT NULL,
                     PRIMARY KEY (deck_id, image_id)
                 );
                 PRAGMA user_version = 7;
                 COMMIT;",
            )?;
        }
        if version < 8 {
            self.connection.execute_batch(
                "BEGIN;
                 CREATE TABLE props (
                     id INTEGER PRIMARY KEY,
                     position INTEGER NOT NULL,
                     name TEXT NOT NULL,
                     slide_width INTEGER NOT NULL,
                     slide_height INTEGER NOT NULL,
                     slide TEXT NOT NULL
                 );
                 CREATE TABLE prop_images (
                     prop_id INTEGER NOT NULL REFERENCES props(id) ON DELETE CASCADE,
                     image_id TEXT NOT NULL,
                     PRIMARY KEY (prop_id, image_id)
                 );
                 PRAGMA user_version = 8;
                 COMMIT;",
            )?;
        }
        if version < 9 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE prop_images RENAME COLUMN prop_id TO design_id;
                 CREATE TABLE themes (
                     id INTEGER PRIMARY KEY,
                     position INTEGER NOT NULL,
                     name TEXT NOT NULL,
                     slide_width INTEGER NOT NULL,
                     slide_height INTEGER NOT NULL,
                     slide TEXT NOT NULL
                 );
                 CREATE TABLE theme_images (
                     design_id INTEGER NOT NULL REFERENCES themes(id) ON DELETE CASCADE,
                     image_id TEXT NOT NULL,
                     PRIMARY KEY (design_id, image_id)
                 );
                 PRAGMA user_version = 9;
                 COMMIT;",
            )?;
        }
        if version < 10 {
            self.connection.execute_batch(
                "BEGIN;
                 CREATE TABLE screens (
                     id INTEGER PRIMARY KEY,
                     position INTEGER NOT NULL,
                     name TEXT NOT NULL,
                     slide_width INTEGER NOT NULL,
                     slide_height INTEGER NOT NULL,
                     slide TEXT NOT NULL
                 );
                 CREATE TABLE screen_images (
                     design_id INTEGER NOT NULL REFERENCES screens(id) ON DELETE CASCADE,
                     image_id TEXT NOT NULL,
                     PRIMARY KEY (design_id, image_id)
                 );
                 CREATE TABLE display_screens (
                     display TEXT PRIMARY KEY,
                     screen_id INTEGER NOT NULL REFERENCES screens(id) ON DELETE CASCADE
                 );
                 PRAGMA user_version = 10;
                 COMMIT;",
            )?;
        }
        if version < 11 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE screens ADD COLUMN hide_slide INTEGER NOT NULL DEFAULT 0;
                 PRAGMA user_version = 11;
                 COMMIT;",
            )?;
        }
        if version < 12 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE screens ADD COLUMN fade_ms INTEGER;
                 PRAGMA user_version = 12;
                 COMMIT;",
            )?;
        }
        if version < 13 {
            self.connection.execute_batch(
                "BEGIN;
                 CREATE TABLE media (
                     id TEXT PRIMARY KEY,
                     kind TEXT NOT NULL,
                     width INTEGER NOT NULL,
                     height INTEGER NOT NULL,
                     duration_ms INTEGER NOT NULL,
                     file TEXT NOT NULL
                 );
                 PRAGMA user_version = 13;
                 COMMIT;",
            )?;
        }
        if version < 14 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE media ADD COLUMN source TEXT NOT NULL DEFAULT '';
                 PRAGMA user_version = 14;
                 COMMIT;",
            )?;
        }
        if version < 15 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE media ADD COLUMN state TEXT NOT NULL DEFAULT 'converted';
                 PRAGMA user_version = 15;
                 COMMIT;",
            )?;
        }
        if version < 16 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE media ADD COLUMN name TEXT NOT NULL DEFAULT '';
                 ALTER TABLE media ADD COLUMN poster TEXT;
                 PRAGMA user_version = 16;
                 COMMIT;",
            )?;
        }
        if version < 17 {
            self.connection.execute_batch(
                "BEGIN;
                 CREATE TABLE macros (
                     id INTEGER PRIMARY KEY,
                     position INTEGER NOT NULL,
                     name TEXT NOT NULL,
                     stacks TEXT NOT NULL
                 );
                 PRAGMA user_version = 17;
                 COMMIT;",
            )?;
        }
        if version < 18 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE macros ADD COLUMN symbol TEXT NOT NULL DEFAULT 'Star';
                 ALTER TABLE macros ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
                 PRAGMA user_version = 18;
                 COMMIT;",
            )?;
        }
        if version < 19 {
            self.connection.execute_batch(
                "BEGIN;
                 UPDATE macros SET stacks = '[]';
                 PRAGMA user_version = 19;
                 COMMIT;",
            )?;
        }
        if version < 20 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE props ADD COLUMN fade_ms INTEGER;
                 PRAGMA user_version = 20;
                 COMMIT;",
            )?;
        }
        if version < 21 {
            // Everything left out, as Hide slide content did before.
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE screens ADD COLUMN hidden_kinds INTEGER NOT NULL DEFAULT 15;
                 PRAGMA user_version = 21;
                 COMMIT;",
            )?;
        }
        if version < 22 {
            self.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE macros ADD COLUMN hotkey TEXT;
                 PRAGMA user_version = 22;
                 COMMIT;",
            )?;
        }
        Ok(())
    }

    /// Version 4: songs are called decks. The rows are copied into new
    /// `decks` tables (the search index is rebuilt) and the `songs` tables
    /// are dropped. Nothing is lost.
    fn upgrade_to_version_4(&self) -> Result<(), DbError> {
        self.connection.execute_batch(
            "BEGIN;
             CREATE TABLE decks (
                 id           INTEGER PRIMARY KEY,
                 title        TEXT NOT NULL,
                 title_key    TEXT NOT NULL UNIQUE,
                 category_id  INTEGER REFERENCES categories(id) ON DELETE SET NULL,
                 slides       TEXT NOT NULL,
                 lyrics       TEXT NOT NULL,
                 modified     INTEGER NOT NULL,
                 slide_width  INTEGER NOT NULL DEFAULT 1920,
                 slide_height INTEGER NOT NULL DEFAULT 1080
             );
             INSERT INTO decks(id, title, title_key, category_id, slides, lyrics, modified,
                               slide_width, slide_height)
                 SELECT id, title, title_key, category_id, slides, lyrics, modified,
                        slide_width, slide_height
                 FROM songs;
             DROP TABLE songs_search;
             DROP TABLE songs;
             CREATE INDEX decks_by_category ON decks(category_id);
             CREATE VIRTUAL TABLE decks_search USING fts5(
                 title, lyrics,
                 content = 'decks', content_rowid = 'id',
                 tokenize = 'unicode61 remove_diacritics 2'
             );
             INSERT INTO decks_search(decks_search) VALUES ('rebuild');
             CREATE TRIGGER decks_added AFTER INSERT ON decks BEGIN
                 INSERT INTO decks_search(rowid, title, lyrics)
                 VALUES (new.id, new.title, new.lyrics);
             END;
             CREATE TRIGGER decks_removed AFTER DELETE ON decks BEGIN
                 INSERT INTO decks_search(decks_search, rowid, title, lyrics)
                 VALUES ('delete', old.id, old.title, old.lyrics);
             END;
             CREATE TRIGGER decks_changed AFTER UPDATE ON decks BEGIN
                 INSERT INTO decks_search(decks_search, rowid, title, lyrics)
                 VALUES ('delete', old.id, old.title, old.lyrics);
                 INSERT INTO decks_search(rowid, title, lyrics)
                 VALUES (new.id, new.title, new.lyrics);
             END;
             PRAGMA user_version = 4;
             COMMIT;",
        )?;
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
        self.remove_old_decks()?;
        self.connection
            .execute_batch("BEGIN; DELETE FROM songs; PRAGMA user_version = 3; COMMIT;")?;
        Ok(())
    }

    /// Logs how many songs an upgrade is about to remove.
    fn remove_old_decks(&self) -> Result<(), DbError> {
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
        self.remove_old_decks()?;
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

    // ---------------------------------------------------------------------
    // Decks (written by the operator)
    // ---------------------------------------------------------------------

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
                                slide_height = ?7, fade_ms = ?8, author = ?9,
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
                            deck.fade_ms,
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
                               slide_width, slide_height, fade_ms, author, copyright,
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
                deck.fade_ms,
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
                        decks.slide_width, decks.slide_height, decks.fade_ms,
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
                        row.get::<_, Option<u32>>(5)?,
                        DeckInfo {
                            author: row.get(6)?,
                            copyright: row.get(7)?,
                            ccli_number: row.get(8)?,
                        },
                    ))
                },
            )
            .optional()?;
        let Some((title, category, slides, slide_size, fade_ms, info)) = row else {
            return Ok(None);
        };
        Ok(Some(LibraryDeck {
            title,
            category,
            slide_size,
            slides: serde_json::from_str::<Vec<Slide>>(&slides)?,
            fade_ms,
            info,
        }))
    }

    /// Saves an edited deck's slides, slide size, fade time and song details
    /// (the slide editor saves library decks directly, ADR-0009). Its title
    /// and category aren't changed.
    pub fn save_deck(&self, id: DeckId, deck: &LibraryDeck) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE decks SET slides = ?1, lyrics = ?2, slide_width = ?3, slide_height = ?4,
                              fade_ms = ?5, modified = ?6, author = ?7, copyright = ?8,
                              ccli_number = ?9
             WHERE id = ?10",
            params![
                serde_json::to_string(&deck.slides)?,
                lyrics_of(&deck.slides),
                deck.slide_size.width,
                deck.slide_size.height,
                deck.fade_ms,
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

    /// Every design of `kind`, in the order they are listed.
    pub fn designs(&self, kind: DesignKind) -> Result<Vec<(DesignId, Design)>, DbError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, name, slide_width, slide_height, slide, {}, {}, {} FROM {} ORDER BY position, id",
            kind.hide_slide_column(),
            kind.fade_column(),
            kind.hidden_kinds_column(),
            kind.table()
        ))?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, DesignId>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, u32>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, Option<u32>>(6)?,
                row.get::<_, u8>(7)?,
            ))
        })?;
        let mut designs = Vec::new();
        for row in rows {
            let (id, name, width, height, slide, hide_slide, fade_ms, hidden_kinds) = row?;
            designs.push((
                id,
                Design {
                    name,
                    slide_size: SlideSize { width, height },
                    slide: serde_json::from_str(&slide)?,
                    hide_slide,
                    hidden_kinds: model::HiddenKinds::from_bits(hidden_kinds),
                    fade_ms,
                },
            ));
        }
        Ok(designs)
    }

    /// Every design of `kind` by id and name, in list order (without
    /// reading their slides).
    pub fn design_names(&self, kind: DesignKind) -> Result<Vec<(DesignId, String)>, DbError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, name FROM {} ORDER BY position, id",
            kind.table()
        ))?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The screen each display uses (ADR-0034), by display name. A display
    /// that isn't listed uses the default look.
    pub fn display_screens(&self) -> Result<std::collections::HashMap<String, DesignId>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT display, screen_id FROM display_screens")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Sets the screen display `display` uses, or the default look with
    /// `None`. Written by the operator only (ADR-0008).
    pub fn set_display_screen(
        &self,
        display: &str,
        screen: Option<DesignId>,
    ) -> Result<(), DbError> {
        match screen {
            Some(screen) => self.connection.execute(
                "INSERT INTO display_screens (display, screen_id) VALUES (?1, ?2)
                 ON CONFLICT(display) DO UPDATE SET screen_id = excluded.screen_id",
                params![display, screen],
            )?,
            None => self
                .connection
                .execute("DELETE FROM display_screens WHERE display = ?1", [display])?,
        };
        Ok(())
    }

    /// Every macro (ADR-0065), in the order they are listed.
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

    /// Adds a design of `kind` at the end of its list.
    pub fn add_design(&self, kind: DesignKind, design: &Design) -> Result<DesignId, DbError> {
        let table = kind.table();
        self.connection.execute(
            &format!(
                "INSERT INTO {table} (position, name, slide_width, slide_height, slide)
                 VALUES ((SELECT COALESCE(MAX(position), -1) + 1 FROM {table}), ?1, ?2, ?3, ?4)"
            ),
            params![
                design.name,
                design.slide_size.width,
                design.slide_size.height,
                serde_json::to_string(&design.slide)?
            ],
        )?;
        let id = self.connection.last_insert_rowid();
        self.set_hide_slide(kind, id, design)?;
        self.set_design_images(kind, id, &design.slide)?;
        Ok(id)
    }

    /// Saves an edited design.
    pub fn save_design(
        &self,
        kind: DesignKind,
        id: DesignId,
        design: &Design,
    ) -> Result<(), DbError> {
        self.connection.execute(
            &format!(
                "UPDATE {} SET name = ?1, slide_width = ?2, slide_height = ?3, slide = ?4
                 WHERE id = ?5",
                kind.table()
            ),
            params![
                design.name,
                design.slide_size.width,
                design.slide_size.height,
                serde_json::to_string(&design.slide)?,
                id
            ],
        )?;
        self.set_hide_slide(kind, id, design)?;
        self.set_design_images(kind, id, &design.slide)?;
        Ok(())
    }

    /// Saves a screen's Hide slide and fade settings (other designs don't
    /// have them).
    fn set_hide_slide(
        &self,
        kind: DesignKind,
        id: DesignId,
        design: &Design,
    ) -> Result<(), DbError> {
        if kind == DesignKind::Screen {
            self.connection.execute(
                "UPDATE screens SET hide_slide = ?1, fade_ms = ?2, hidden_kinds = ?3 WHERE id = ?4",
                params![
                    design.hide_slide,
                    design.fade_ms,
                    design.hidden_kinds.bits(),
                    id
                ],
            )?;
        }
        // A prop's fade on and off (ADR-0069).
        if kind == DesignKind::Prop {
            self.connection.execute(
                "UPDATE props SET fade_ms = ?1 WHERE id = ?2",
                params![design.fade_ms, id],
            )?;
        }
        Ok(())
    }

    /// Deletes a design. Its pictures are removed with the next
    /// [`Database::remove_unused_images`] unless something else uses them.
    pub fn delete_design(&self, kind: DesignKind, id: DesignId) -> Result<(), DbError> {
        self.connection
            .execute(&format!("DELETE FROM {} WHERE id = ?1", kind.table()), [id])?;
        Ok(())
    }

    /// Records which pictures design `id` uses, so they are kept.
    fn set_design_images(
        &self,
        kind: DesignKind,
        id: DesignId,
        slide: &Slide,
    ) -> Result<(), DbError> {
        let table = kind.images_table();
        self.connection
            .execute(&format!("DELETE FROM {table} WHERE design_id = ?1"), [id])?;
        for file in files_used(std::slice::from_ref(slide)) {
            self.connection.execute(
                &format!("INSERT OR IGNORE INTO {table} (design_id, image_id) VALUES (?1, ?2)"),
                params![id, file],
            )?;
        }
        Ok(())
    }

    /// Records which pictures deck `id` uses (ADR-0023), so pictures no
    /// deck uses can be removed.
    fn set_deck_images(&self, id: DeckId, slides: &[Slide]) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM deck_images WHERE deck_id = ?1", [id])?;
        for file in files_used(slides) {
            self.connection.execute(
                "INSERT OR IGNORE INTO deck_images (deck_id, image_id) VALUES (?1, ?2)",
                params![id, file],
            )?;
        }
        Ok(())
    }

    /// Stores a picture (ADR-0023). A picture already stored (same name)
    /// is left as it is.
    pub fn put_image(&self, image: &StoredImage) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO images (id, kind, width, height, data) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                image.id.as_str(),
                kind_name(image.kind),
                image.width,
                image.height,
                image.bytes
            ],
        )?;
        Ok(())
    }

    /// A stored picture's kind and size, without its bytes (the output
    /// engine asks which pictures move, ADR-0054).
    pub fn image_info(&self, id: &ImageId) -> Result<Option<(ImageKind, u32, u32)>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT kind, width, height FROM images WHERE id = ?1",
                [id.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, u32>(2)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.and_then(|(kind, width, height)| Some((kind_of(&kind)?, width, height))))
    }

    /// A stored picture, if it is there.
    pub fn image(&self, id: &ImageId) -> Result<Option<StoredImage>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT kind, width, height, data FROM images WHERE id = ?1",
                [id.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, u32>(2)?,
                        row.get::<_, Vec<u8>>(3)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.and_then(|(kind, width, height, bytes)| {
            Some(StoredImage {
                id: id.clone(),
                kind: kind_of(&kind)?,
                width,
                height,
                bytes,
            })
        }))
    }

    /// Removes every stored picture that no library deck, prop, theme or
    /// screen uses, that isn't a video's poster, and that
    /// isn't in `in_use` (what the operator has open: the playlist, undo
    /// history, the clipboard). Returns how many were removed. This is how
    /// a playlist's pictures leave the database once it is closed, unless
    /// its decks were added to the library (ADR-0023).
    pub fn remove_unused_images(&self, in_use: &[ImageId]) -> Result<usize, DbError> {
        let stored: Vec<String> = self
            .connection
            .prepare(
                "SELECT id FROM images
                 WHERE id NOT IN (SELECT image_id FROM deck_images)
                   AND id NOT IN (SELECT image_id FROM prop_images)
                   AND id NOT IN (SELECT image_id FROM theme_images)
                   AND id NOT IN (SELECT image_id FROM screen_images)
                   AND id NOT IN (SELECT poster FROM media WHERE poster IS NOT NULL)",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut removed = 0;
        for id in stored {
            if !in_use.iter().any(|used| used.as_str() == id) {
                removed += self
                    .connection
                    .execute("DELETE FROM images WHERE id = ?1", [&id])?;
            }
        }
        Ok(removed)
    }

    /// Forgets every sound (ADR-0056) that no library deck, prop, theme or
    /// screen uses and that isn't in `in_use` (what the operator has open),
    /// and returns their records, for the caller to delete their files.
    /// Sounds are cleaned up like pictures, since files carry them;
    /// videos aren't (a saved playlist only refers to them, ADR-0040).
    pub fn remove_unused_sounds(&self, in_use: &[MediaId]) -> Result<Vec<StoredMedia>, DbError> {
        let unused: Vec<StoredMedia> = self
            .connection
            .prepare(
                "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
                 WHERE kind = 'audio'
                   AND id NOT IN (SELECT image_id FROM deck_images)
                   AND id NOT IN (SELECT image_id FROM prop_images)
                   AND id NOT IN (SELECT image_id FROM theme_images)
                   AND id NOT IN (SELECT image_id FROM screen_images)",
            )?
            .query_map([], media_row_with_id)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|sound| !in_use.contains(&sound.id))
            .collect();
        for sound in &unused {
            self.connection
                .execute("DELETE FROM media WHERE id = ?1", [sound.id.as_str()])?;
        }
        Ok(unused)
    }

    /// Records a video in the media folder (ADR-0037), or updates its
    /// record (when it has been converted, ADR-0039).
    pub fn put_media(&self, media: &StoredMedia) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO media (id, kind, width, height, duration_ms, file, source, state, name)
             VALUES (?1, ?8, ?2, ?3, ?4, ?5, ?1, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET width = excluded.width, height = excluded.height,
                 duration_ms = excluded.duration_ms, file = excluded.file, state = excluded.state,
                 name = excluded.name, kind = excluded.kind",
            params![
                media.id.as_str(),
                media.width,
                media.height,
                i64::try_from(media.duration_ms).unwrap_or(i64::MAX),
                media.file,
                media.state.name(),
                media.name,
                media.kind.name()
            ],
        )?;
        Ok(())
    }

    /// A recorded video, if it is there.
    pub fn media(&self, id: &MediaId) -> Result<Option<StoredMedia>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT width, height, duration_ms, file, state, name, kind FROM media WHERE id = ?1",
                [id.as_str()],
                |row| media_row(id.clone(), row),
            )
            .optional()?)
    }

    /// Every video still waiting to be converted (ADR-0039): their
    /// conversion carries on after a restart.
    pub fn media_converting(&self) -> Result<Vec<StoredMedia>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
             WHERE state = 'converting'",
        )?;
        let rows = statement.query_map([], media_row_with_id)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every video without a poster yet (ADR-0044): added before posters
    /// were made, or whose poster couldn't be made. Sounds have none.
    pub fn media_without_poster(&self) -> Result<Vec<StoredMedia>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT width, height, duration_ms, file, state, name, kind, id FROM media
             WHERE poster IS NULL AND kind = 'video'",
        )?;
        let rows = statement.query_map([], media_row_with_id)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Stores `poster` (a picture from the video, ADR-0044) and makes it
    /// video `id`'s poster. Nothing happens if the video isn't recorded.
    pub fn set_media_poster(&self, id: &MediaId, poster: &StoredImage) -> Result<(), DbError> {
        self.in_transaction(|database| {
            database.put_image(poster)?;
            database.connection.execute(
                "UPDATE media SET poster = ?2 WHERE id = ?1",
                params![id.as_str(), poster.id.as_str()],
            )?;
            Ok(())
        })
    }

    /// Video `id`'s poster, if it has one.
    pub fn media_poster(&self, id: &MediaId) -> Result<Option<StoredImage>, DbError> {
        let poster: Option<String> = self
            .connection
            .query_row(
                "SELECT poster FROM media WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        match poster {
            Some(poster) => match ImageId::from_hex(&poster) {
                Some(poster) => self.image(&poster),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }

    /// Forgets every video (Settings → Video → Purge, ADR-0040) and
    /// returns their names and files, for the caller to delete from the
    /// media folder. Videos aren't removed automatically like pictures: a
    /// saved playlist may still need one.
    pub fn clear_media(&self) -> Result<Vec<(MediaId, String)>, DbError> {
        let stored: Vec<(String, String)> = self
            .connection
            .prepare("SELECT id, file FROM media")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        self.connection.execute("DELETE FROM media", [])?;
        Ok(stored
            .into_iter()
            .filter_map(|(id, file)| Some((MediaId::from_hex(&id)?, file)))
            .collect())
    }

    /// How many pictures are stored.
    pub fn image_count(&self) -> Result<u32, DbError> {
        Ok(self
            .connection
            .query_row("SELECT COUNT(*) FROM images", [], |row| row.get(0))?)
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

/// How a picture's kind is written in the database.
fn kind_name(kind: ImageKind) -> &'static str {
    match kind {
        ImageKind::WebP => "webp",
        ImageKind::Gif => "gif",
        ImageKind::Svg => "svg",
    }
}

fn kind_of(name: &str) -> Option<ImageKind> {
    match name {
        "webp" => Some(ImageKind::WebP),
        "gif" => Some(ImageKind::Gif),
        "svg" => Some(ImageKind::Svg),
        _ => None,
    }
}

/// A `media` row (width, height, duration, file, state) as a video.
fn media_row(id: MediaId, row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMedia> {
    Ok(StoredMedia {
        id,
        width: row.get(0)?,
        height: row.get(1)?,
        duration_ms: u64::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
        file: row.get(3)?,
        state: model::MediaState::from_name(&row.get::<_, String>(4)?),
        name: row.get(5)?,
        kind: model::MediaKind::from_name(&row.get::<_, String>(6)?),
    })
}

/// A video or sound from a row of `width, height, duration_ms, file,
/// state, name, kind, id`.
fn media_row_with_id(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMedia> {
    let id = MediaId::from_hex(&row.get::<_, String>(7)?).ok_or_else(|| {
        rusqlite::Error::InvalidColumnType(7, "id".into(), rusqlite::types::Type::Text)
    })?;
    media_row(id, row)
}

/// The names of every picture and video `slides` use, as the `*_images`
/// tables record them.
fn files_used(slides: &[Slide]) -> Vec<String> {
    let pictures = model::images_used(slides)
        .into_iter()
        .map(|id| id.as_str().to_string());
    let videos = model::media_used(slides)
        .into_iter()
        .map(|id| id.as_str().to_string());
    pictures.chain(videos).collect()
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
mod tests {
    use super::*;
    use model::Design;

    fn deck(title: &str, category: Option<&str>, lyrics: &[&str]) -> LibraryDeck {
        LibraryDeck {
            title: title.into(),
            category: category.map(str::to_string),
            slide_size: SlideSize::default(),
            slides: lyrics
                .iter()
                .map(|text| Slide::from_text(*text, SlideSize::default()))
                .collect(),
            fade_ms: None,
            info: DeckInfo::default(),
        }
    }

    fn titles(results: &[DeckSummary]) -> Vec<&str> {
        results.iter().map(|deck| deck.title.as_str()).collect()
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
    fn decks_round_trip_with_their_category() {
        let database = database();
        let original = deck(
            "Amazing Grace",
            Some("Hymns"),
            &["Amazing grace", "Was blind"],
        );
        let Added::New(id) = database
            .add_deck(&original, OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        assert_eq!(database.deck(id).expect("reads"), Some(original));
        assert_eq!(database.deck_count().expect("counts"), 1);
    }

    #[test]
    fn same_titles_ignore_case_and_spaces() {
        let database = database();
        database
            .add_deck(&deck("Amazing Grace", None, &["v1"]), OnSameTitle::Skip)
            .expect("adds");
        assert!(
            database
                .deck_with_title("  amazing   GRACE ")
                .expect("looks up")
                .is_some()
        );
        assert_eq!(
            database
                .add_deck(&deck("amazing grace", None, &["v2"]), OnSameTitle::Skip)
                .expect("adds"),
            Added::Skipped
        );
    }

    #[test]
    fn overwrite_replaces_in_place() {
        let database = database();
        let Added::New(id) = database
            .add_deck(&deck("Deck", None, &["old"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        assert_eq!(
            database
                .add_deck(&deck("Deck", Some("New"), &["new"]), OnSameTitle::Overwrite)
                .expect("adds"),
            Added::Overwrote(id)
        );
        let stored = database.deck(id).expect("reads").expect("exists");
        assert_eq!(
            stored.slides,
            vec![Slide::from_text("new", SlideSize::default())]
        );
        assert_eq!(stored.category.as_deref(), Some("New"));
        assert_eq!(database.deck_count().expect("counts"), 1);
    }

    #[test]
    fn keep_both_numbers_the_new_deck() {
        let database = database();
        for _ in 0..3 {
            database
                .add_deck(&deck("Deck", None, &["x"]), OnSameTitle::KeepBoth)
                .expect("adds");
        }
        let all = database.search("", CategoryFilter::All).expect("lists");
        assert_eq!(titles(&all), ["Deck", "Deck (2)", "Deck (3)"]);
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
                .add_deck(&deck(title, None, &[lyrics]), OnSameTitle::Skip)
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
            .add_deck(
                &deck("It's Well", None, &["peace like a river"]),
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
    fn categories_filter_and_deleting_one_keeps_its_decks() {
        let database = database();
        database
            .add_deck(&deck("Hymn", Some("Hymns"), &["a"]), OnSameTitle::Skip)
            .expect("adds");
        database
            .add_deck(&deck("Loose", None, &["b"]), OnSameTitle::Skip)
            .expect("adds");
        let hymns = database
            .category_named("hymns")
            .expect("finds, ignoring case");
        let categories = database.categories().expect("lists");
        assert_eq!(categories.len(), 1);
        assert_eq!(categories[0].deck_count, 1);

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
        assert_eq!(database.deck_count().expect("counts"), 2, "decks stay");
        assert!(
            database
                .deck(1)
                .expect("reads")
                .is_some_and(|deck| deck.category.is_none())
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
    fn clear_deletes_decks_but_keeps_categories() {
        let database = database();
        database
            .add_deck(&deck("Hymn", Some("Hymns"), &["a"]), OnSameTitle::Skip)
            .expect("adds");
        database.clear_library().expect("clears");
        assert_eq!(database.deck_count().expect("counts"), 0);
        assert!(
            database
                .search("a", CategoryFilter::All)
                .expect("searches")
                .is_empty()
        );
        assert_eq!(database.categories().expect("lists").len(), 1);
    }

    #[test]
    fn export_contains_every_category_and_deck() {
        let database = database();
        database.category_named("Empty").expect("creates");
        let hymn = deck("Hymn", Some("Hymns"), &["a"]);
        database.add_deck(&hymn, OnSameTitle::Skip).expect("adds");
        let library = database.export_library().expect("exports");
        assert_eq!(library.categories, ["Empty", "Hymns"]);
        assert_eq!(library.decks, vec![hymn]);
    }

    #[test]
    fn a_failed_transaction_saves_nothing() {
        let database = database();
        let result = database.in_transaction(|database| {
            database.add_deck(&deck("A", None, &["a"]), OnSameTitle::Skip)?;
            Err::<(), _>(DbError::EmptyName)
        });
        assert!(result.is_err());
        assert_eq!(database.deck_count().expect("counts"), 0);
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

    /// Builds a 1,000-deck library and times searches (Phase 4: "search
    /// results update as you type with no visible lag"). Run by hand:
    /// `OPENPRESENTER_BENCH_DB=/path/to/openpresenter.db cargo test -p
    /// database --release -- --ignored --nocapture benchmark`.
    #[test]
    #[ignore = "benchmark; run by hand"]
    fn benchmark_a_thousand_decks() {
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
            "deck",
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
                    database.add_deck(
                        &LibraryDeck {
                            title,
                            category: Some(categories[number % categories.len()].to_string()),
                            slide_size: SlideSize::default(),
                            slides,
                            fade_ms: None,
                            info: DeckInfo::default(),
                        },
                        OnSameTitle::KeepBoth,
                    )?;
                }
                Ok(())
            })
            .expect("fills");
        println!("filled 1000 decks in {:?}", started.elapsed());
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
            .add_deck(&deck("Deck", None, &["old words"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        let mut slide = Slide::from_text("brand new words", SlideSize::STANDARD);
        if let model::Element::Text(text_box) = &mut slide.elements[0] {
            text_box.style.weight = 700;
        }
        database
            .save_deck(
                id,
                &LibraryDeck {
                    title: "Ignored".into(),
                    category: None,
                    slide_size: SlideSize::STANDARD,
                    slides: vec![slide.clone()],
                    fade_ms: Some(800),
                    info: DeckInfo {
                        author: "John Newton".into(),
                        copyright: "Public Domain".into(),
                        ccli_number: Some(22025),
                    },
                },
            )
            .expect("saves");
        let stored = database.deck(id).expect("reads").expect("exists");
        assert_eq!(stored.slide_size, SlideSize::STANDARD);
        assert_eq!(stored.fade_ms, Some(800));
        assert_eq!(stored.info.author, "John Newton");
        assert_eq!(stored.info.ccli_number, Some(22025));
        assert_eq!(stored.title, "Deck", "the title isn't changed");
        assert_eq!(stored.slides, vec![slide]);
        assert_eq!(
            titles(
                &database
                    .search("brand", CategoryFilter::All)
                    .expect("searches")
            ),
            ["Deck"]
        );
        assert!(
            database
                .search("old", CategoryFilter::All)
                .expect("searches")
                .is_empty()
        );
    }

    #[test]
    fn upgrading_from_an_older_version_empties_the_decks_only() {
        let folder = std::env::temp_dir().join(format!("opdb-upgrade-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let path = folder.join(FILE_NAME);
        {
            let database = Database::open(&path).expect("opens");
            database.add_display("PJ", "Audience").expect("writes");
            database.set_setting("key", "value").expect("writes");
            database.category_named("Hymns").expect("writes");
            database
                .add_deck(&deck("Deck", Some("Hymns"), &["words"]), OnSameTitle::Skip)
                .expect("adds");
        }
        // Make it look like a version 1 database again: the songs table
        // without slide sizes.
        let raw = Connection::open(&path).expect("opens raw");
        raw.execute_batch(
            "DROP TABLE macros;
             DROP TABLE media;
             DROP TABLE display_screens;
             DROP TABLE screen_images;
             DROP TABLE screens;
             DROP TABLE theme_images;
             DROP TABLE themes;
             DROP TABLE prop_images;
             DROP TABLE props;
             DROP TABLE deck_images;
             DROP TABLE images;
             DROP TABLE decks_search;
             DROP TABLE decks;
             CREATE TABLE songs (
                 id          INTEGER PRIMARY KEY,
                 title       TEXT NOT NULL,
                 title_key   TEXT NOT NULL UNIQUE,
                 category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
                 slides      TEXT NOT NULL,
                 lyrics      TEXT NOT NULL,
                 modified    INTEGER NOT NULL
             );
             CREATE VIRTUAL TABLE songs_search USING fts5(
                 title, lyrics, content = 'songs', content_rowid = 'id'
             );
             INSERT INTO songs VALUES (1, 'Old', 'old', NULL, '[]', '', 0);
             PRAGMA user_version = 1;",
        )
        .expect("downgrades");
        drop(raw);

        let database = Database::open(&path).expect("upgrades");
        assert_eq!(database.deck_count().expect("counts"), 0);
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
    fn upgrading_from_version_3_keeps_every_song_as_a_deck() {
        let folder = std::env::temp_dir().join(format!("opdb-v4-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let path = folder.join(FILE_NAME);
        // A version 3 database, made the way version 3 made it.
        {
            let raw = Connection::open(&path).expect("opens raw");
            let old = Database { connection: raw };
            old.create_version_1().expect("v1");
            old.upgrade_to_version_2().expect("v2");
            old.upgrade_to_version_3().expect("v3");
            let slides =
                serde_json::to_string(&[Slide::from_text("Amazing grace", SlideSize::default())])
                    .expect("encodes");
            old.connection
                .execute(
                    "INSERT INTO songs(title, title_key, slides, lyrics, modified)
                     VALUES ('Amazing Grace', 'amazing grace', ?1, 'Amazing grace', 0)",
                    [slides],
                )
                .expect("adds a song");
        }
        let database = Database::open(&path).expect("upgrades");
        assert_eq!(database.deck_count().expect("counts"), 1);
        assert_eq!(
            titles(
                &database
                    .search("amaz", CategoryFilter::All)
                    .expect("searches")
            ),
            ["Amazing Grace"],
            "the search index was rebuilt"
        );
        let Added::New(_) = database
            .add_deck(&deck("New", None, &["fresh words"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        assert_eq!(
            titles(
                &database
                    .search("fresh", CategoryFilter::All)
                    .expect("searches")
            ),
            ["New"],
            "the triggers work"
        );
        drop(database);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn duplicates_are_numbered_and_keep_the_category() {
        let database = database();
        let Added::New(original) = database
            .add_deck(&deck("Grace", Some("Hymns"), &["words"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        let first = database
            .duplicate_deck(original)
            .expect("duplicates")
            .expect("exists");
        let second = database
            .duplicate_deck(first)
            .expect("duplicates")
            .expect("exists");
        let title = |id| database.deck(id).expect("reads").expect("exists").title;
        assert_eq!(title(first), "Grace [1]");
        assert_eq!(title(second), "Grace [2]");
        let copy = database.deck(second).expect("reads").expect("exists");
        assert_eq!(copy.category.as_deref(), Some("Hymns"));
        assert_eq!(database.duplicate_deck(9999).expect("reads"), None);
    }

    #[test]
    fn decks_can_be_renamed_but_not_to_a_taken_title() {
        let database = database();
        let Added::New(first) = database
            .add_deck(&deck("First", None, &["a"]), OnSameTitle::Skip)
            .expect("adds")
        else {
            panic!("should be new");
        };
        database
            .add_deck(&deck("Second", None, &["b"]), OnSameTitle::Skip)
            .expect("adds");
        database.rename_deck(first, "  Renamed ").expect("renames");
        assert_eq!(
            database.deck(first).expect("reads").expect("exists").title,
            "Renamed"
        );
        assert!(database.deck_with_title("renamed").expect("reads") == Some(first));
        // Changing only the capitals of its own title is fine.
        database.rename_deck(first, "RENAMED").expect("renames");
        assert!(matches!(
            database.rename_deck(first, "second"),
            Err(DbError::TitleTaken(_))
        ));
        assert!(matches!(
            database.rename_deck(first, "  "),
            Err(DbError::EmptyName)
        ));
    }

    fn picture(name: &[u8]) -> StoredImage {
        StoredImage {
            id: ImageId::of(name),
            kind: ImageKind::WebP,
            width: 10,
            height: 10,
            bytes: name.to_vec(),
        }
    }

    fn deck_with_picture(title: &str, image: &StoredImage) -> LibraryDeck {
        let mut deck = deck(title, None, &["Words"]);
        deck.slides[0]
            .elements
            .push(model::Element::Image(model::ImageBox::new_on(
                SlideSize::default(),
                image.id.clone(),
                10,
                10,
            )));
        deck
    }

    #[test]
    fn pictures_are_stored_once_and_read_back() {
        let database = Database::open_in_memory().expect("opens");
        let image = picture(b"a picture");
        database.put_image(&image).expect("stores");
        database.put_image(&image).expect("stores again");
        assert_eq!(database.image_count().expect("counts"), 1);
        assert_eq!(database.image(&image.id).expect("reads"), Some(image));
        assert_eq!(
            database.image(&ImageId::of(b"missing")).expect("reads"),
            None
        );
    }

    #[test]
    fn unused_pictures_are_removed_and_used_ones_kept() {
        let database = Database::open_in_memory().expect("opens");
        let in_library = picture(b"in a library deck");
        let open = picture(b"in the open playlist");
        let unused = picture(b"in nothing");
        for image in [&in_library, &open, &unused] {
            database.put_image(image).expect("stores");
        }
        let Added::New(id) = database
            .add_deck(
                &deck_with_picture("Deck", &in_library),
                OnSameTitle::KeepBoth,
            )
            .expect("adds")
        else {
            panic!("a new deck");
        };
        assert_eq!(
            database
                .remove_unused_images(std::slice::from_ref(&open.id))
                .expect("cleans"),
            1
        );
        assert!(database.image(&unused.id).expect("reads").is_none());
        assert!(database.image(&open.id).expect("reads").is_some());
        // The playlist closes: its picture goes; the library's stays.
        database.remove_unused_images(&[]).expect("cleans");
        assert!(database.image(&open.id).expect("reads").is_none());
        assert!(database.image(&in_library.id).expect("reads").is_some());
        // Deleting the deck lets its picture go too.
        database.delete_deck(id).expect("deletes");
        database.remove_unused_images(&[]).expect("cleans");
        assert_eq!(database.image_count().expect("counts"), 0);
    }

    #[test]
    fn macros_are_kept_in_order_with_their_blocks() {
        let database = Database::open_in_memory().expect("opens");
        let mut first = model::Macro {
            name: "Walk-in".into(),
            stacks: vec![model::BlockStack {
                x: 10,
                y: -20,
                blocks: vec![
                    model::Block::WhenMacroRuns,
                    model::Block::Forward { slides: 2 },
                    model::Block::Repeat {
                        times: 3,
                        body: vec![model::Block::BlackDisplay {
                            display: "SHARP DLP PJ".into(),
                        }],
                    },
                ],
            }],
            ..model::Macro::default()
        };
        let first_id = database.add_macro(&first).expect("adds");
        let second_id = database
            .add_macro(&model::Macro {
                name: "Clear".into(),
                ..model::Macro::default()
            })
            .expect("adds");
        let listed = database.macros().expect("reads");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0], (first_id, first.clone()));
        assert_eq!(listed[1].0, second_id);
        first.name = "Walk-in music".into();
        first.stacks[0]
            .blocks
            .push(model::Block::Wait { tenths: 15 });
        first.symbol = model::MacroSymbol::Music;
        first.pinned = true;
        first.hotkey = Some("control+alt+Digit1".into());
        database.save_macro(first_id, &first).expect("saves");
        assert_eq!(database.macros().expect("reads")[0].1, first);
        database.delete_macro(first_id).expect("deletes");
        assert_eq!(database.macros().expect("reads").len(), 1);
    }

    #[test]
    fn designs_are_kept_in_order_and_saved_by_kind() {
        let database = Database::open_in_memory().expect("opens");
        let first = database
            .add_design(DesignKind::Prop, &Design::new("Logo"))
            .expect("adds");
        let second = database
            .add_design(DesignKind::Prop, &Design::new("Lower third"))
            .expect("adds");
        database
            .add_design(DesignKind::Theme, &Design::new("Worship"))
            .expect("adds");
        let names = |database: &Database, kind| {
            database
                .designs(kind)
                .expect("reads")
                .into_iter()
                .map(|(_, design)| design.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&database, DesignKind::Prop), ["Logo", "Lower third"]);
        assert_eq!(names(&database, DesignKind::Theme), ["Worship"]);
        let mut edited = Design::new("Church logo");
        edited.slide = Slide::from_text("Welcome", SlideSize::default());
        edited.slide_size = SlideSize::STANDARD;
        database
            .save_design(DesignKind::Prop, first, &edited)
            .expect("saves");
        assert_eq!(
            database.designs(DesignKind::Prop).expect("reads")[0],
            (first, edited)
        );
        database
            .delete_design(DesignKind::Prop, second)
            .expect("deletes");
        assert_eq!(names(&database, DesignKind::Prop), ["Church logo"]);
        assert_eq!(
            names(&database, DesignKind::Theme),
            ["Worship"],
            "themes are separate"
        );
    }

    #[test]
    fn a_version_8_database_keeps_its_props_and_their_pictures() {
        let database = Database::open_in_memory().expect("opens");
        let logo = picture(b"a logo");
        database.put_image(&logo).expect("stores");
        let mut design = Design::new("Logo");
        design.slide = deck_with_picture("Deck", &logo).slides.remove(0);
        database
            .add_design(DesignKind::Prop, &design)
            .expect("adds");
        // Back to how version 8 left it.
        database
            .connection
            .execute_batch(
                "DROP TABLE macros;
                 DROP TABLE media;
                 DROP TABLE display_screens;
                 DROP TABLE screen_images;
                 DROP TABLE screens;
                 DROP TABLE theme_images;
                 DROP TABLE themes;
                 ALTER TABLE prop_images RENAME COLUMN design_id TO prop_id;
                 ALTER TABLE props DROP COLUMN fade_ms;
                 PRAGMA user_version = 8;",
            )
            .expect("fakes version 8");
        database.migrate().expect("upgrades");
        database.remove_unused_images(&[]).expect("cleans");
        assert!(database.image(&logo.id).expect("reads").is_some());
        assert_eq!(database.designs(DesignKind::Prop).expect("reads").len(), 1);
        database
            .add_design(DesignKind::Theme, &Design::new("Worship"))
            .expect("themes work");
    }

    #[test]
    fn displays_remember_their_screen_until_it_is_deleted() {
        let database = Database::open_in_memory().expect("opens");
        let front = database
            .add_design(DesignKind::Screen, &Design::new("Front"))
            .expect("adds");
        let lobby = database
            .add_design(DesignKind::Screen, &Design::new("Lobby"))
            .expect("adds");
        assert_eq!(
            database.design_names(DesignKind::Screen).expect("reads"),
            [(front, "Front".to_string()), (lobby, "Lobby".to_string())]
        );
        database
            .set_display_screen("Projector", Some(front))
            .expect("sets");
        database
            .set_display_screen("TV", Some(lobby))
            .expect("sets");
        database
            .set_display_screen("Projector", Some(lobby))
            .expect("changes");
        let screens = database.display_screens().expect("reads");
        assert_eq!(screens.get("Projector"), Some(&lobby));
        // Back to the default look.
        database.set_display_screen("TV", None).expect("clears");
        assert_eq!(database.display_screens().expect("reads").get("TV"), None);
        // A screen keeps its Hide slide setting.
        let mut back = Design::new("Back");
        back.hide_slide = true;
        back.fade_ms = Some(250);
        back.hidden_kinds.text = false;
        let back_id = database
            .add_design(DesignKind::Screen, &back)
            .expect("adds");
        assert!(
            database
                .designs(DesignKind::Screen)
                .expect("reads")
                .iter()
                .any(|(id, design)| *id == back_id
                    && design.hide_slide
                    && design.fade_ms == Some(250)
                    && !design.hidden_kinds.text
                    && design.hidden_kinds.images)
        );
        // Deleting a screen puts its displays back on the default look.
        database
            .delete_design(DesignKind::Screen, lobby)
            .expect("deletes");
        assert!(database.display_screens().expect("reads").is_empty());
    }

    #[test]
    fn videos_are_recorded_updated_and_purged() {
        let database = Database::open_in_memory().expect("opens");
        let id = MediaId::from_hex(&"cd".repeat(16)).expect("hex");
        let video = StoredMedia {
            id: id.clone(),
            width: 1920,
            height: 1080,
            duration_ms: 30_000,
            file: format!("converting/{}.webm", id.as_str()),
            state: model::MediaState::Converting,
            name: "Welcome.webm".into(),
            kind: model::MediaKind::Video,
        };
        database.put_media(&video).expect("records");
        assert_eq!(database.media(&id).expect("reads"), Some(video.clone()));
        assert_eq!(
            database.media_converting().expect("reads"),
            std::slice::from_ref(&video)
        );
        // Converted: the same name, a new file and state.
        let video = StoredMedia {
            file: format!("{}.mp4", id.as_str()),
            state: model::MediaState::Converted,
            ..video
        };
        database.put_media(&video).expect("updates");
        assert_eq!(database.media(&id).expect("reads"), Some(video.clone()));
        assert!(database.media_converting().expect("reads").is_empty());
        // Its poster (ADR-0044): a picture that is kept while the video is.
        assert_eq!(
            database.media_without_poster().expect("reads"),
            std::slice::from_ref(&video)
        );
        let poster = picture(b"poster");
        assert_eq!(database.image_info(&poster.id).expect("reads"), None);
        database.set_media_poster(&id, &poster).expect("stores");
        assert_eq!(
            database.media_poster(&id).expect("reads"),
            Some(poster.clone())
        );
        assert!(database.media_without_poster().expect("reads").is_empty());
        assert_eq!(
            database.image_info(&poster.id).expect("reads"),
            Some((poster.kind, poster.width, poster.height))
        );
        assert_eq!(database.remove_unused_images(&[]).expect("cleans"), 0);
        // A sound (ADR-0055): its kind comes back, and it needs no poster.
        let sound_id = MediaId::from_hex(&"ef".repeat(16)).expect("hex");
        let sound = StoredMedia {
            id: sound_id.clone(),
            width: 0,
            height: 0,
            duration_ms: 180_000,
            file: format!("{}.m4a", sound_id.as_str()),
            state: model::MediaState::Converted,
            name: "Walk-in.mp3".into(),
            kind: model::MediaKind::Audio,
        };
        database.put_media(&sound).expect("records");
        assert_eq!(
            database.media(&sound_id).expect("reads"),
            Some(sound.clone())
        );
        assert!(database.media_without_poster().expect("reads").is_empty());
        // Sounds go when nothing uses them, like pictures; videos stay.
        assert!(
            database
                .remove_unused_sounds(std::slice::from_ref(&sound_id))
                .expect("cleans")
                .is_empty(),
            "in use"
        );
        assert_eq!(
            database.remove_unused_sounds(&[]).expect("cleans"),
            std::slice::from_ref(&sound)
        );
        assert_eq!(database.media(&sound_id).expect("reads"), None);
        assert!(
            database.media(&id).expect("reads").is_some(),
            "the video stays"
        );
        database.put_media(&sound).expect("records again");
        assert_eq!(
            database.clear_media().expect("purges").len(),
            2,
            "the sound is purged with the videos"
        );
        database.put_media(&video).expect("records again");
        // Videos stay until purged (a saved playlist may need one).
        assert_eq!(
            database.clear_media().expect("purges"),
            [(id.clone(), video.file)]
        );
        assert_eq!(database.media(&id).expect("reads"), None);
    }

    #[test]
    fn pictures_on_props_and_themes_are_kept() {
        let database = Database::open_in_memory().expect("opens");
        for kind in [DesignKind::Prop, DesignKind::Theme, DesignKind::Screen] {
            let logo = picture(b"a logo");
            database.put_image(&logo).expect("stores");
            let mut design = Design::new("Logo");
            design.slide = deck_with_picture("Deck", &logo).slides.remove(0);
            let id = database.add_design(kind, &design).expect("adds");
            database.remove_unused_images(&[]).expect("cleans");
            assert!(
                database.image(&logo.id).expect("reads").is_some(),
                "{kind:?}"
            );
            database.delete_design(kind, id).expect("deletes");
            database.remove_unused_images(&[]).expect("cleans");
            assert_eq!(database.image_count().expect("counts"), 0, "{kind:?}");
        }
    }

    #[test]
    fn saving_a_deck_updates_the_pictures_it_uses() {
        let database = Database::open_in_memory().expect("opens");
        let first = picture(b"first");
        let second = picture(b"second");
        database.put_image(&first).expect("stores");
        database.put_image(&second).expect("stores");
        let Added::New(id) = database
            .add_deck(&deck_with_picture("Deck", &first), OnSameTitle::KeepBoth)
            .expect("adds")
        else {
            panic!("a new deck");
        };
        database
            .save_deck(id, &deck_with_picture("Deck", &second))
            .expect("saves");
        database.remove_unused_images(&[]).expect("cleans");
        assert!(
            database.image(&first.id).expect("reads").is_none(),
            "no longer used"
        );
        assert!(database.image(&second.id).expect("reads").is_some());
        // Clearing the library frees everything.
        database.clear_library().expect("clears");
        database.remove_unused_images(&[]).expect("cleans");
        assert_eq!(database.image_count().expect("counts"), 0);
    }
}
