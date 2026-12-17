//! Whole libraries: `.oplib`, and `.opb` bundles.

use crate::container::reading::decode_container;
use crate::container::writing::encode_container;
use crate::error::FileError;
use crate::packed::{PackedFile, PackedSound, PackedVideo, load_packed, save_packed};
use model::{Library, Presentation, StoredImage};
use std::path::{Path, PathBuf};

/// File extension of library files, without the dot.
pub const LIBRARY_EXTENSION: &str = "oplib";

/// First bytes of every `.oplib` file (ADR-0004).
const LIBRARY_MAGIC: &[u8; 8] = b"OPENPLIB";

/// File extension of playlist bundles (ADR-0004), without the dot.
pub const BUNDLE_EXTENSION: &str = "opb";

/// First bytes of every `.opb` bundle (ADR-0004).
const BUNDLE_MAGIC: &[u8; 8] = b"OPENPBND";

/// Encodes a whole library and its pictures as the bytes of a `.oplib`
/// file (ADR-0004).
pub fn encode_library(
    library: &Library,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    encode_container(LIBRARY_MAGIC, library, images, sounds)
}

/// Reads a library and its pictures from the bytes of a `.oplib` file.
pub fn decode_library(
    bytes: &[u8],
) -> Result<(Library, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_container(LIBRARY_MAGIC, bytes, FileError::NotALibrary)
}

/// Exports a library to a `.oplib` file with its pictures and the videos
/// its decks use (ADR-0004): each video with the file it is copied from.
/// The videos are copied in as they are, a piece at a time, so a library
/// with gigabytes of video never has to fit in memory. Written to a
/// temporary file first, like [`save`](crate::save). Slow with videos: call it off the
/// UI thread.
pub fn save_library(
    path: &Path,
    library: &Library,
    images: &[StoredImage],
    sounds: &[PackedSound],
    videos: &[(PackedVideo, PathBuf)],
) -> Result<(), FileError> {
    save_packed(path, LIBRARY_MAGIC, library, (images, sounds), videos)
}

/// Exports a playlist as a bundle (`.opb`, ADR-0004): the presentation,
/// its pictures and the videos its slides use, each video with the file it
/// is copied from, written like [`save_library`]. Slow with videos: call it
/// off the UI thread.
pub fn save_bundle(
    path: &Path,
    presentation: &Presentation,
    images: &[StoredImage],
    sounds: &[PackedSound],
    videos: &[(PackedVideo, PathBuf)],
) -> Result<(), FileError> {
    save_packed(path, BUNDLE_MAGIC, presentation, (images, sounds), videos)
}

/// Opens a `.oplib` library file: reads its library, pictures and list of
/// videos, not the videos themselves.
pub fn load_library(path: &Path) -> Result<LibraryFile, FileError> {
    load_packed(path, LIBRARY_MAGIC, FileError::NotALibrary)
}

/// An opened `.oplib` file.
pub type LibraryFile = PackedFile<Library>;

/// An opened `.opb` bundle (ADR-0004).
pub type BundleFile = PackedFile<Presentation>;

/// Opens a playlist bundle (`.opb`, ADR-0004): reads its presentation,
/// pictures and list of videos, not the videos themselves. A bundle is
/// read-only: it opens as a new playlist, saved elsewhere as `.opp`.
pub fn load_bundle(path: &Path) -> Result<BundleFile, FileError> {
    load_packed(path, BUNDLE_MAGIC, FileError::NotABundle)
}

#[cfg(test)]
#[path = "../tests/unit/libraries.rs"]
mod tests;
