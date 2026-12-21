//! Presentations: `.opp`.

use crate::container::reading::{decode_container, read_file};
use crate::container::writing::{encode_container, write_atomically};
use crate::error::FileError;
use crate::packed::Attachments;
use model::Presentation;
use std::path::Path;

/// File extension, without the dot.
pub const EXTENSION: &str = "opp";

/// First bytes of every `.opp` file.
const MAGIC: &[u8; 8] = b"OPENPRES";

/// Encodes a presentation and the pictures, sounds and fonts its slides
/// use as the bytes of a `.opp` file.
pub fn encode(
    presentation: &Presentation,
    attachments: &Attachments,
) -> Result<Vec<u8>, FileError> {
    encode_container(MAGIC, presentation, attachments)
}

/// Reads a presentation and what it carries from the bytes of a `.opp`
/// file.
pub fn decode(bytes: &[u8]) -> Result<(Presentation, Attachments), FileError> {
    decode_container(MAGIC, bytes, FileError::NotAPresentation)
}

/// Saves a presentation with its pictures, sounds and fonts. Writes a
/// temporary file next to `path` and renames it over the old one, so a
/// crash never leaves half a file.
pub fn save(
    path: &Path,
    presentation: &Presentation,
    attachments: &Attachments,
) -> Result<(), FileError> {
    write_atomically(path, &encode(presentation, attachments)?)
}

/// Opens a presentation file: the presentation and what it carries.
pub fn load(path: &Path) -> Result<(Presentation, Attachments), FileError> {
    decode(&read_file(path)?)
}

#[cfg(test)]
#[path = "../tests/unit/presentations.rs"]
mod tests;
