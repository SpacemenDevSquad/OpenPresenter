//! Single presentations from the library: `.opd`.

use crate::container::reading::{decode_container, read_file};
use crate::container::writing::{encode_container, write_atomically};
use crate::error::FileError;
use crate::packed::PackedSound;
use model::{LibraryDeck, StoredImage};
use std::path::Path;

/// File extension of deck files (one library deck, ADR-0004), without the
/// dot.
pub const DECK_EXTENSION: &str = "opd";

/// First bytes of every `.opd` file (ADR-0004).
const DECK_MAGIC: &[u8; 8] = b"OPENPDCK";

/// Encodes one library deck and its pictures as the bytes of a `.opd` file
/// (ADR-0004): its title, category, size, fade, song details and slides.
pub fn encode_deck(
    deck: &LibraryDeck,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    encode_container(DECK_MAGIC, deck, images, sounds)
}

/// Reads a deck and its pictures from the bytes of a `.opd` file.
pub fn decode_deck(
    bytes: &[u8],
) -> Result<(LibraryDeck, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_container(DECK_MAGIC, bytes, FileError::NotADeck)
}

/// Exports a deck to a `.opd` file, atomically like [`save`](crate::save).
pub fn save_deck(
    path: &Path,
    deck: &LibraryDeck,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<(), FileError> {
    write_atomically(path, &encode_deck(deck, images, sounds)?)
}

/// Opens a `.opd` deck file.
pub fn load_deck(
    path: &Path,
) -> Result<(LibraryDeck, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_deck(&read_file(path)?)
}

#[cfg(test)]
#[path = "../tests/unit/decks.rs"]
mod tests;
