//! # OpenPresenter database
//!
//! The app's one local SQLite database, `openpresenter.db` (ADR-0004). It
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
//! The library is in the settings folder, or in a folder the user chose
//! ([`Place`]). It is moved, replaced or restored only while neither app
//! has it open ([`LibraryChange`]); [`make_backup`] copies it at any time.
//!
//! ## Schema
//!
//! Version 1, OpenPresenter 1.0's (ADR-0004), stored in `PRAGMA
//! user_version`; `PRAGMA application_id` marks the file as OpenPresenter's
//! ([`APPLICATION_ID`]). A newer version is refused rather than misread. A
//! database without the mark is from a pre-release version: it is refused
//! as damaged, and the operator renames it aside at startup
//! ([`set_aside_prerelease`]). From 1.0 on, every schema change comes with
//! an upgrade step that keeps the user's data.
//!
//! Slides are stored as JSON so the database stays readable with ordinary
//! SQLite tools. The tables:
//!
//! - `settings`: the operator's settings, key and value.
//! - `displays` (written by the output engine) and `display_screens`, the
//!   screen each display uses (written by the operator; a display without a
//!   row uses the default look, ADR-0010).
//! - `categories`, `decks` and `decks_search`, the library (ADR-0004); the
//!   search index follows `decks` through triggers.
//! - `images` (pictures, ADR-0009) and `media` (videos and sounds, whose
//!   files are in the media folder, [`media_folder`], ADR-0011).
//! - `props`, `themes` and `screens`, the designs (ADR-0010).
//! - `deck_images`, `prop_images`, `theme_images` and `screen_images`: every
//!   file a deck or design uses, pictures and videos alike, so unused ones
//!   can be removed.
//! - `macros` (ADR-0014): each with its name, place in the list, symbol,
//!   pin, hotkey and blocks (JSON).

mod connection;
mod designs;
mod displays;
mod error;
mod library;
mod macros;
mod media;
mod paths;
mod place;
mod prerelease;
mod schema;
mod settings;

pub use designs::{DesignId, DesignKind};
pub use displays::DisplaySetup;
pub use error::DbError;
pub use library::categories::{Category, CategoryFilter, CategoryId};
pub use library::decks::{Added, DeckId, DeckSummary, OnSameTitle};
pub use macros::MacroId;
pub use media::pictures::PictureInfo;
pub use paths::{FILE_NAME, library_path, media_folder};
pub use place::backups::{Backup, backup_folder_in, backups_in, make_backup};
pub use place::change::LibraryChange;
pub use place::location::Place;
pub use prerelease::set_aside_prerelease;
use rusqlite::Connection;
pub use schema::{APPLICATION_ID, SCHEMA_VERSION};

/// An open connection to the database.
pub struct Database {
    connection: Connection,
}

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
