//! # ProPresenter 7 import
//!
//! Turns ProPresenter 7 songs (`.pro` files) and playlists (`.proplaylist`
//! files) into OpenPresenter decks and playlists (ADR-0007).
//!
//! What comes over:
//! - each slide's **text** (every text box on it, where and as it was, with
//!   its shadow, letter outline and line spacing), and its shapes as
//!   rectangles;
//! - **groups** (Verse 1, Chorus) as slide labels, with their colors;
//! - the slide order of the song's **arrangement** (the one chosen in
//!   ProPresenter or in the playlist, else the first), so repeated choruses
//!   appear where they are sung; without one, each group once, in order;
//! - the song's **author, copyright and CCLI number**;
//! - in playlists: songs in order, and **headers** as dividers.
//!
//! What doesn't is reported, never dropped silently: pictures, video and
//! audio on slides, some styling, and playlist entries that aren't songs.
//!
//! ## Boundaries
//!
//! - Reads files; produces `model` types. No UI, no database.
//! - Used by the operator only.

mod colors;
mod convert;
mod error;
mod paths;
mod playlist;
mod proto;
mod rtf;
mod song;

pub use error::ImportError;
pub use paths::{is_playlist_file, is_song_file};
pub use playlist::{Playlist, read_playlist_file};
pub use song::{Song, find_songs, read_song, read_song_file, read_song_files};

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
