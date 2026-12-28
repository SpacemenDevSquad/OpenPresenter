//! The tables, and the version they are at.

use crate::Database;
use crate::error::DbError;
use crate::prerelease::versions;

/// The schema version this build creates and understands.
pub const SCHEMA_VERSION: u32 = 1;

/// `PRAGMA application_id` of OpenPresenter's databases since 1.0: "OPPR".
/// Pre-release databases don't have it.
pub const APPLICATION_ID: i32 = 0x4F50_5052;

impl Database {
    /// Creates the tables in a brand-new database, or checks that an
    /// existing one is a 1.0 database this build understands.
    pub(crate) fn migrate(&self) -> Result<(), DbError> {
        let (version, application) = versions(&self.connection)?;
        if version == 0 {
            return self.create_schema();
        }
        if application != APPLICATION_ID {
            return Err(DbError::Damaged);
        }
        if version > SCHEMA_VERSION {
            return Err(DbError::NewerSchema(version));
        }
        Ok(())
    }

    /// The whole schema, version 1, in one transaction.
    fn create_schema(&self) -> Result<(), DbError> {
        self.connection.execute_batch(&format!(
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
             CREATE TABLE decks (
                 id           INTEGER PRIMARY KEY,
                 title        TEXT NOT NULL,
                 title_key    TEXT NOT NULL UNIQUE,
                 category_id  INTEGER REFERENCES categories(id) ON DELETE SET NULL,
                 slides       TEXT NOT NULL,
                 lyrics       TEXT NOT NULL,
                 modified     INTEGER NOT NULL,
                 slide_width  INTEGER NOT NULL DEFAULT 1920,
                 slide_height INTEGER NOT NULL DEFAULT 1080,
                 transition   TEXT NOT NULL,
                 author       TEXT NOT NULL DEFAULT '',
                 copyright    TEXT NOT NULL DEFAULT '',
                 ccli_number  INTEGER
             );
             CREATE INDEX decks_by_category ON decks(category_id);
             CREATE VIRTUAL TABLE decks_search USING fts5(
                 title, lyrics,
                 content = 'decks', content_rowid = 'id',
                 tokenize = 'unicode61 remove_diacritics 2'
             );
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
             CREATE TABLE images (
                 id     TEXT PRIMARY KEY,
                 kind   TEXT NOT NULL,
                 width  INTEGER NOT NULL,
                 height INTEGER NOT NULL,
                 name   TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE deck_images (
                 deck_id  INTEGER NOT NULL REFERENCES decks(id) ON DELETE CASCADE,
                 image_id TEXT NOT NULL,
                 PRIMARY KEY (deck_id, image_id)
             );
             CREATE TABLE props (
                 id           INTEGER PRIMARY KEY,
                 key          INTEGER NOT NULL UNIQUE DEFAULT (random()),
                 position     INTEGER NOT NULL,
                 name         TEXT NOT NULL,
                 slide_width  INTEGER NOT NULL,
                 slide_height INTEGER NOT NULL,
                 slide        TEXT NOT NULL,
                 transition   TEXT
             );
             CREATE TABLE prop_images (
                 design_id INTEGER NOT NULL REFERENCES props(id) ON DELETE CASCADE,
                 image_id  TEXT NOT NULL,
                 PRIMARY KEY (design_id, image_id)
             );
             CREATE TABLE themes (
                 id           INTEGER PRIMARY KEY,
                 position     INTEGER NOT NULL,
                 name         TEXT NOT NULL,
                 slide_width  INTEGER NOT NULL,
                 slide_height INTEGER NOT NULL,
                 slide        TEXT NOT NULL
             );
             CREATE TABLE theme_images (
                 design_id INTEGER NOT NULL REFERENCES themes(id) ON DELETE CASCADE,
                 image_id  TEXT NOT NULL,
                 PRIMARY KEY (design_id, image_id)
             );
             CREATE TABLE screens (
                 id           INTEGER PRIMARY KEY,
                 position     INTEGER NOT NULL,
                 name         TEXT NOT NULL,
                 slide_width  INTEGER NOT NULL,
                 slide_height INTEGER NOT NULL,
                 slide        TEXT NOT NULL,
                 hide_slide     INTEGER NOT NULL DEFAULT 0,
                 hidden_kinds   INTEGER NOT NULL DEFAULT 31,
                 hide_by_class  INTEGER NOT NULL DEFAULT 0,
                 hidden_classes TEXT NOT NULL DEFAULT '[]'
             );
             CREATE TABLE screen_images (
                 design_id INTEGER NOT NULL REFERENCES screens(id) ON DELETE CASCADE,
                 image_id  TEXT NOT NULL,
                 PRIMARY KEY (design_id, image_id)
             );
             CREATE TABLE display_screens (
                 display   TEXT PRIMARY KEY,
                 screen_id INTEGER NOT NULL REFERENCES screens(id) ON DELETE CASCADE
             );
             CREATE TABLE media (
                 id          TEXT PRIMARY KEY,
                 kind        TEXT NOT NULL,
                 width       INTEGER NOT NULL,
                 height      INTEGER NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 file        TEXT NOT NULL,
                 source      TEXT NOT NULL DEFAULT '',
                 state       TEXT NOT NULL DEFAULT 'converted',
                 name        TEXT NOT NULL DEFAULT '',
                 poster      TEXT
             );
             CREATE TABLE macros (
                 id       INTEGER PRIMARY KEY,
                 key      INTEGER NOT NULL UNIQUE DEFAULT (random()),
                 position INTEGER NOT NULL,
                 name     TEXT NOT NULL,
                 stacks   TEXT NOT NULL,
                 symbol   TEXT NOT NULL DEFAULT 'Star',
                 pinned   INTEGER NOT NULL DEFAULT 0,
                 hotkey   TEXT
             );
             CREATE TABLE remote_devices (
                 id        INTEGER PRIMARY KEY,
                 name      TEXT NOT NULL,
                 key       TEXT NOT NULL UNIQUE,
                 paired_at INTEGER NOT NULL,
                 last_seen INTEGER
             );
             CREATE TABLE timers (
                 id            INTEGER PRIMARY KEY,
                 key           INTEGER NOT NULL UNIQUE DEFAULT (random()),
                 position      INTEGER NOT NULL,
                 name          TEXT NOT NULL,
                 counts        TEXT NOT NULL,
                 keep_counting INTEGER NOT NULL DEFAULT 0
             );
             PRAGMA application_id = {APPLICATION_ID};
             PRAGMA user_version = {SCHEMA_VERSION};
             COMMIT;"
        ))?;
        Ok(())
    }
}
