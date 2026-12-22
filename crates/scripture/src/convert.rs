//! A whole translation as the Free Use Bible API serves it
//! (`complete.simple.json`), made into a [`Bible`]: only the verses' words
//! are kept, not headings, line breaks, footnotes or audio links.

use crate::bible::{Bible, Book, Chapter, Translation, Verse};
use crate::error::ScriptureError;
use serde::Deserialize;

#[derive(Deserialize)]
struct Served {
    translation: ServedTranslation,
    books: Vec<ServedBook>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServedTranslation {
    id: String,
    name: String,
    #[serde(default)]
    english_name: String,
    #[serde(default)]
    short_name: String,
    #[serde(default)]
    language: String,
    #[serde(default)]
    language_english_name: String,
    #[serde(default)]
    text_direction: String,
    #[serde(default)]
    website: String,
    #[serde(default)]
    license_url: String,
}

#[derive(Deserialize)]
struct ServedBook {
    id: String,
    name: String,
    chapters: Vec<ServedChapterEntry>,
}

#[derive(Deserialize)]
struct ServedChapterEntry {
    chapter: ServedChapter,
}

#[derive(Deserialize)]
struct ServedChapter {
    number: u16,
    content: Vec<Content>,
}

/// A piece of a chapter: a verse, or something else (a heading, a line
/// break…), which is skipped.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Content {
    #[serde(rename = "verse")]
    Verse { number: u16, text: String },
    #[serde(other)]
    Other,
}

/// Reads `complete.simple.json`'s bytes. A translation without a single
/// verse counts as damaged.
pub fn convert(json: &[u8]) -> Result<Bible, ScriptureError> {
    let served: Served =
        serde_json::from_slice(json).map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    let books: Vec<Book> = served
        .books
        .into_iter()
        .map(|book| Book {
            id: book.id,
            name: book.name,
            chapters: book
                .chapters
                .into_iter()
                .map(|entry| Chapter {
                    number: entry.chapter.number,
                    verses: entry
                        .chapter
                        .content
                        .into_iter()
                        .filter_map(|content| match content {
                            Content::Verse { number, text } => Some(Verse {
                                number,
                                text: text.trim().to_string(),
                            }),
                            Content::Other => None,
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    let has_verses = books
        .iter()
        .flat_map(|book| &book.chapters)
        .any(|chapter| !chapter.verses.is_empty());
    if !has_verses {
        return Err(ScriptureError::Damaged("it has no verses".into()));
    }
    let served = served.translation;
    Ok(Bible {
        translation: Translation {
            english_name: if served.english_name.is_empty() {
                served.name.clone()
            } else {
                served.english_name
            },
            id: served.id,
            name: served.name,
            short_name: served.short_name,
            language: served.language,
            language_name: served.language_english_name,
            right_to_left: served.text_direction == "rtl",
            website: served.website,
            license_url: served.license_url,
        },
        books,
    })
}

#[cfg(test)]
#[path = "../tests/unit/convert.rs"]
mod tests;
