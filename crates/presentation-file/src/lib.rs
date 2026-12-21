//! # OpenPresenter presentation files (`.opp`) and library files (`.oplib`)
//!
//! Reads and writes OpenPresenter's own file type: one self-contained file
//! per presentation, as small as possible, so it is easy to send to other
//! people. The format is described in ADR-0004:
//!
//! ```text
//! "OPENPRES" | format version u16 | section count u16 | section table | section bytes
//! ```
//!
//! The data section is the [`model::Presentation`], encoded with
//! `postcard` and compressed with Brotli at its highest quality. Pictures
//! and sounds travel in sections of their own, stored as they are.
//!
//! Format 3 is the current one (ADR-0004). Files from the pre-release
//! versions aren't read. From 1.0 on, a file saved by any released version
//! keeps opening: a new format version comes with code that reads the
//! older ones.
//!
//! Library files (`.oplib`, ADR-0004) use the same container with their own
//! magic, `OPENPLIB`, and a [`model::Library`] as the data. They also carry
//! (ADR-0004) the videos their decks use: a list of them
//! ([`PackedVideo`]), then each video file's bytes as they are, in a
//! section of its own. Those are written and read a piece at a time
//! ([`save_library`], [`LibraryFile::copy_video`]), so a library with
//! gigabytes of video never has to fit in memory.
//!
//! Sounds travel inside `.opp`, `.opd` and `.oplib` files as pictures do
//! (ADR-0012): each with its record and bytes, in one section. So do the
//! font files the slides use that aren't bundled (ADR-0002), each with its
//! name. Videos never do: they go in bundles and libraries only.
//!
//! Playlist bundles (`.opb`, ADR-0004) are a presentation with its pictures
//! and videos, packed like a library (magic `OPENPBND`), to take a whole
//! playlist to another computer. They are only read, never saved to.
//!
//! Deck files (`.opd`, ADR-0004) hold one library deck to share: magic
//! `OPENPDCK`, a [`model::LibraryDeck`] as the data.
//!
//! Macro files (`.opm`, ADR-0014) hold one macro to share: magic
//! `OPENPMAC`, its name, symbol and blocks as the data. The blocks are
//! kept as JSON text, as in the database, since `postcard` can't read
//! back the untagged [`model::TextValue`].
//!
//! (Text imports are in the `import-text` crate, ADR-0007.)
//!
//! ## Boundaries
//!
//! - Converts between files and `model` types. No UI, no rendering.
//! - Used by the operator only. The output engine never opens files
//!   (ADR-0001).

mod container;
mod decks;
mod error;
mod libraries;
mod macros;
mod packed;
mod plain_text;
mod presentations;

pub use container::format::FORMAT_VERSION;
pub use decks::{DECK_EXTENSION, decode_deck, encode_deck, load_deck, save_deck};
pub use error::FileError;
pub use libraries::{
    BUNDLE_EXTENSION, BundleFile, LIBRARY_EXTENSION, LibraryFile, decode_library, encode_library,
    load_bundle, load_library, save_bundle, save_library,
};
pub use macros::{MACRO_EXTENSION, decode_macro, encode_macro, load_macro, save_macro};
pub use packed::{Attachments, PackedFile, PackedFont, PackedSound, PackedVideo};
pub use plain_text::item_from_text;
pub use presentations::{EXTENSION, decode, encode, load, save};

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;
