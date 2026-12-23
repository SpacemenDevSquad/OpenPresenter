//! A translation as it is kept (ADR-0022): one compact file,
//! `<scripture folder>/<id>.bin`.
//!
//! The file is `OPBIBLE` and a zero byte, the format version as four
//! little-endian bytes, then the [`Translation`] and the [`Book`]s in
//! `postcard`. The translation comes first and is small, so listing what
//! is downloaded reads only the start of each file. The whole file is
//! about the size of the verses' text (4 MB for a Bible) and is read in
//! one go, so a verse or a phrase can later be found in memory.

use crate::error::{ScriptureError, io};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

/// The extension of a translation's file.
pub const BIBLE_EXTENSION: &str = "bin";

/// The first bytes of every file.
const MAGIC: &[u8; 8] = b"OPBIBLE\0";

/// The format version; a change to the types below changes it.
pub const FORMAT_VERSION: u32 = 1;

/// How much of a file is read to learn its translation: far more than its
/// names and links take.
const HEADER_BYTES: u64 = 16 * 1024;

/// A whole translation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bible {
    /// Which translation it is.
    pub translation: Translation,
    /// Its books, in order.
    pub books: Vec<Book>,
}

/// What a translation is, as the Free Use Bible API describes it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Translation {
    /// The API's name for it, such as "BSB" or "eng_kjv"; also its
    /// file's name.
    pub id: String,
    /// Its name in its own language, such as "Berean Standard Bible".
    pub name: String,
    /// Its name in English.
    pub english_name: String,
    /// Its abbreviation, such as "BSB" or "KJV".
    pub short_name: String,
    /// Its language's code, such as "eng".
    pub language: String,
    /// Its language's name in English, such as "English".
    pub language_name: String,
    /// Written right to left (Hebrew, Arabic…).
    pub right_to_left: bool,
    /// Its website, if it has one.
    pub website: String,
    /// Where its license is, if anywhere.
    pub license_url: String,
}

/// One book of a translation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    /// Its USFM code, the same in every translation, such as "GEN" or
    /// "JHN".
    pub id: String,
    /// Its name in the translation's language, such as "Genesis".
    pub name: String,
    /// Its chapters, in order.
    pub chapters: Vec<Chapter>,
}

/// One chapter of a book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    /// Its number.
    pub number: u16,
    /// Its verses, in order. Some translations leave numbers out.
    pub verses: Vec<Verse>,
}

/// One verse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verse {
    /// Its number.
    pub number: u16,
    /// Its words, without footnotes or headings.
    pub text: String,
}

/// Whether `id` can name a translation's file: 1 to 64 letters, digits,
/// `_` or `-`, so a name from the internet can't point anywhere else.
pub fn plain_id(id: &str) -> Option<&str> {
    let fits = (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'));
    fits.then_some(id)
}

/// The file translation `id` is kept in, if `id` is plain enough to name
/// one.
pub fn bible_file(scripture_folder: &Path, id: &str) -> Option<PathBuf> {
    plain_id(id).map(|id| scripture_folder.join(format!("{id}.{BIBLE_EXTENSION}")))
}

/// Writes `bible` into `scripture_folder`, under a temporary name first,
/// so a half-written file is never taken for a translation. Returns the
/// file.
pub fn write_bible(scripture_folder: &Path, bible: &Bible) -> Result<PathBuf, ScriptureError> {
    let file = bible_file(scripture_folder, &bible.translation.id)
        .ok_or_else(|| ScriptureError::BadId(bible.translation.id.clone()))?;
    std::fs::create_dir_all(scripture_folder).map_err(io(scripture_folder))?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend(FORMAT_VERSION.to_le_bytes());
    let damaged = |error: postcard::Error| ScriptureError::Damaged(error.to_string());
    bytes.extend(postcard::to_stdvec(&bible.translation).map_err(damaged)?);
    bytes.extend(postcard::to_stdvec(&bible.books).map_err(damaged)?);
    // Not ending in `.bin`, so it is never listed.
    let partial = file.with_extension(format!("{BIBLE_EXTENSION}.partial"));
    std::fs::write(&partial, &bytes)
        .and_then(|()| std::fs::rename(&partial, &file))
        .map_err(|source| {
            let _ = std::fs::remove_file(&partial);
            io(&file)(source)
        })?;
    Ok(file)
}

/// Reads a whole translation file.
pub fn read_bible(file: &Path) -> Result<Bible, ScriptureError> {
    let bytes = std::fs::read(file).map_err(io(file))?;
    let (translation, rest) = translation_of(&bytes)?;
    let books =
        postcard::from_bytes(rest).map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    Ok(Bible { translation, books })
}

/// Reads only which translation a file holds (its start).
pub fn read_translation(file: &Path) -> Result<Translation, ScriptureError> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|opened| opened.take(HEADER_BYTES).read_to_end(&mut bytes))
        .map_err(io(file))?;
    Ok(translation_of(&bytes)?.0)
}

/// The translations downloaded into `scripture_folder`, by name. Files
/// that aren't readable translations are left out.
pub fn downloaded(scripture_folder: &Path) -> Vec<Translation> {
    let Ok(entries) = std::fs::read_dir(scripture_folder) else {
        return Vec::new();
    };
    let mut found: Vec<Translation> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == BIBLE_EXTENSION)
        })
        .filter_map(|path| read_translation(&path).ok())
        .collect();
    found.sort_by_key(|translation| translation.name.to_lowercase());
    found
}

/// The translation at the start of a file's bytes, and the bytes after it.
fn translation_of(bytes: &[u8]) -> Result<(Translation, &[u8]), ScriptureError> {
    let damaged = |why: &str| ScriptureError::Damaged(why.to_string());
    let rest = bytes
        .strip_prefix(MAGIC.as_slice())
        .ok_or_else(|| damaged("not a translation file"))?;
    let (version, rest) = rest
        .split_first_chunk::<4>()
        .ok_or_else(|| damaged("the file is cut short"))?;
    if u32::from_le_bytes(*version) != FORMAT_VERSION {
        return Err(damaged("made by another version of OpenPresenter"));
    }
    postcard::take_from_bytes(rest).map_err(|error| ScriptureError::Damaged(error.to_string()))
}

#[cfg(test)]
#[path = "../tests/unit/bible.rs"]
mod tests;
