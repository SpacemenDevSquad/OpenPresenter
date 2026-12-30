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
//! - `images` (pictures, ADR-0009) and `media` (videos and sounds,
//!   ADR-0011): their records. The files are in the media folder,
//!   [`media_folder`]: pictures in its `images` folder, [`images_folder`],
//!   videos in `videos`, [`videos_folder`], and sounds in `sounds`,
//!   [`sounds_folder`].
//! - `props`, `themes` and `screens`, the designs (ADR-0010).
//! - `deck_images`, `prop_images`, `theme_images` and `screen_images`: every
//!   file a deck or design uses, pictures and videos alike, so unused ones
//!   can be removed.
//! - `macros` (ADR-0014): each with its name, place in the list, symbol,
//!   pin, hotkey and blocks (JSON).
//! - `timers`: the quick menu's timers, each with its name, place in the
//!   list, what it counts down (JSON) and whether it counts past zero.
//! - `remote_devices` (ADR-0023): the devices paired to control
//!   OpenPresenter over the network, each with its name, secret key and
//!   when it paired and was last seen.

mod connection;
mod designs;
mod displays;
mod error;
mod keys;
mod library;
mod macros;
mod media;
mod paths;
mod place;
mod prerelease;
mod remote_devices;
mod schema;
mod settings;
mod timers;

pub use designs::{DesignId, DesignKind};
pub use displays::DisplaySetup;
pub use error::DbError;
pub use keys::{Keyed, KeyedEntry};
pub use library::categories::{Category, CategoryFilter, CategoryId};
pub use library::decks::{Added, DeckId, DeckSummary, OnSameTitle};
pub use macros::MacroId;
pub use media::pictures::PictureInfo;
pub use paths::{
    FILE_NAME, fonts_folder, images_folder, library_path, media_folder, scripture_folder,
    sounds_folder, videos_folder, web_files_folder,
};
pub use place::backups::{Backup, backup_folder_in, backups_in, make_backup};
pub use place::change::LibraryChange;
pub use place::location::Place;
pub use place::removal::OwnFiles;
pub use prerelease::set_aside_prerelease;
pub use remote_devices::{RemoteDevice, RemoteDeviceId};
use rusqlite::Connection;
pub use schema::{APPLICATION_ID, SCHEMA_VERSION};
pub use timers::TimerId;

/// An open connection to the database.
pub struct Database {
    connection: Connection,
    /// The media folder beside it, where pictures are kept (ADR-0009).
    media_folder: std::path::PathBuf,
    /// Whether `media_folder` is a temporary one, deleted when the
    /// database closes (an in-memory database's).
    temporary_folder: bool,
}

impl Drop for Database {
    fn drop(&mut self) {
        if self.temporary_folder {
            let _ = std::fs::remove_dir_all(&self.media_folder);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
