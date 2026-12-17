//! Presentations: `.opp`.

use crate::container::reading::{decode_container, read_file};
use crate::container::writing::{encode_container, write_atomically};
use crate::error::FileError;
use crate::packed::PackedSound;
use model::{Presentation, StoredImage};
use std::path::Path;

/// File extension, without the dot.
pub const EXTENSION: &str = "opp";

/// First bytes of every `.opp` file.
const MAGIC: &[u8; 8] = b"OPENPRES";

/// Encodes a presentation and the pictures its slides use as the bytes of
/// a `.opp` file.
pub fn encode(
    presentation: &Presentation,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    encode_container(MAGIC, presentation, images, sounds)
}

/// Reads a presentation and its pictures from the bytes of a `.opp` file.
pub fn decode(
    bytes: &[u8],
) -> Result<(Presentation, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_container(MAGIC, bytes, FileError::NotAPresentation)
}

/// Saves a presentation with its pictures. Writes a temporary file next to
/// `path` and renames it over the old one, so a crash never leaves half a
/// file.
pub fn save(
    path: &Path,
    presentation: &Presentation,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<(), FileError> {
    write_atomically(path, &encode(presentation, images, sounds)?)
}

/// Opens a presentation file: the presentation and its pictures.
pub fn load(path: &Path) -> Result<(Presentation, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode(&read_file(path)?)
}

#[cfg(test)]
#[path = "../tests/unit/presentations.rs"]
mod tests;
