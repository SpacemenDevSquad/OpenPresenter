//! Reading a YouVersion translation online (ADR-0022): its books, chapters
//! and verse numbers, then a chapter's verses when they are wanted.
//! YouVersion's terms forbid keeping its text, so nothing here is written
//! anywhere; the caller keeps what it fetched only while it is shown.

use crate::bible::{Bible, Book, Chapter, Translation, Verse};
use crate::error::ScriptureError;
use crate::source::{MAX_CATALOG_BYTES, agent};
use crate::youversion::{YOUVERSION_API, YouVersionBible, youversion_error};
use serde::Deserialize;

/// A YouVersion translation's outline: its books, chapters and verse
/// numbers with no words yet, and the notice it must be shown with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YouVersionOutline {
    /// The translation, every verse's text empty until its chapter is
    /// fetched with [`fetch_youversion_chapter`].
    pub bible: Bible,
    /// Its copyright, or YouVersion's credit for it; empty if it has
    /// neither.
    pub copyright: String,
}

#[derive(Deserialize)]
struct Index {
    #[serde(default)]
    text_direction: String,
    #[serde(default)]
    books: Vec<IndexBook>,
}

#[derive(Deserialize)]
struct IndexBook {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    chapters: Vec<IndexChapter>,
}

#[derive(Deserialize)]
struct IndexChapter {
    id: String,
    #[serde(default)]
    verses: Vec<IndexVerse>,
}

#[derive(Deserialize)]
struct IndexVerse {
    id: String,
}

#[derive(Deserialize)]
struct About {
    #[serde(default)]
    copyright: Option<String>,
    #[serde(default)]
    promotional_content: Option<String>,
}

#[derive(Deserialize)]
struct Passage {
    content: String,
}

/// Fetches `bible`'s outline and copyright with `key`. Blocking: call it
/// off the window thread. About 1.6 MB, most of it verse numbers.
pub fn fetch_youversion_outline(
    key: &str,
    bible: &YouVersionBible,
) -> Result<YouVersionOutline, ScriptureError> {
    let index = get(key, &format!("bibles/{}/index", bible.id))?;
    let about = get(key, &format!("bibles/{}", bible.id))?;
    Ok(YouVersionOutline {
        bible: parse_youversion_index(bible, &index)?,
        copyright: parse_youversion_copyright(&about)?,
    })
}

/// Fetches chapter `chapter` of book `book` ("JHN") of translation
/// `bible_id`: each verse's number and words. Blocking: call it off the
/// window thread.
pub fn fetch_youversion_chapter(
    key: &str,
    bible_id: u32,
    book: &str,
    chapter: u16,
) -> Result<Vec<Verse>, ScriptureError> {
    let path = format!("bibles/{bible_id}/passages/{book}.{chapter}?format=html");
    let passage: Passage = serde_json::from_slice(&get(key, &path)?)
        .map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    Ok(parse_youversion_html(&passage.content))
}

/// One GET of the API with `key`.
fn get(key: &str, path: &str) -> Result<Vec<u8>, ScriptureError> {
    agent()
        .get(format!("{YOUVERSION_API}/{path}"))
        .header("X-YVP-App-Key", key.trim())
        .call()
        .map_err(youversion_error)?
        .body_mut()
        .with_config()
        .limit(MAX_CATALOG_BYTES)
        .read_to_vec()
        .map_err(youversion_error)
}

/// Reads `/bibles/{id}/index` as `bible`'s outline. Chapters and verses
/// without a number (introductions) are left out; a verse numbered "1-2"
/// counts as 1.
pub fn parse_youversion_index(
    bible: &YouVersionBible,
    json: &[u8],
) -> Result<Bible, ScriptureError> {
    let index: Index =
        serde_json::from_slice(json).map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    let books = index
        .books
        .into_iter()
        .map(|book| Book {
            name: if book.title.trim().is_empty() {
                book.id.clone()
            } else {
                book.title
            },
            id: book.id,
            chapters: book
                .chapters
                .into_iter()
                .filter_map(|chapter| {
                    Some(Chapter {
                        number: leading_number(&chapter.id)?,
                        verses: chapter
                            .verses
                            .iter()
                            .filter_map(|verse| leading_number(&verse.id))
                            .map(|number| Verse {
                                number,
                                text: String::new(),
                            })
                            .collect(),
                    })
                })
                .collect(),
        })
        .filter(|book: &Book| !book.chapters.is_empty())
        .collect();
    Ok(Bible {
        translation: Translation {
            id: format!("youversion-{}", bible.id),
            name: bible.name().to_string(),
            english_name: bible.title.clone(),
            short_name: bible.abbreviation.clone(),
            language: bible.language_tag.clone(),
            language_name: String::new(),
            right_to_left: index.text_direction == "rtl",
            website: String::new(),
            license_url: String::new(),
        },
        books,
    })
}

/// Reads `/bibles/{id}`: its copyright, else YouVersion's credit for it.
pub fn parse_youversion_copyright(json: &[u8]) -> Result<String, ScriptureError> {
    let about: About =
        serde_json::from_slice(json).map_err(|error| ScriptureError::Damaged(error.to_string()))?;
    Ok([about.copyright, about.promotional_content]
        .into_iter()
        .flatten()
        .map(|text| squeeze_spaces(&text))
        .find(|text| !text.is_empty())
        .unwrap_or_default())
}

/// Splits a passage's HTML into verses. Each verse starts at a
/// `<span class="yv-v" v="16">` mark; its number label and any notes or
/// headings are left out, and words before the first mark are dropped.
pub fn parse_youversion_html(html: &str) -> Vec<Verse> {
    let mut verses: Vec<Verse> = Vec::new();
    // For each open element, whether its words are left out.
    let mut open: Vec<bool> = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        let Some(start) = rest.find('<') else {
            add_words(&mut verses, &open, rest);
            break;
        };
        add_words(&mut verses, &open, &rest[..start]);
        let Some(length) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start + 1..start + length];
        rest = &rest[start + length + 1..];
        if let Some(closed) = tag.strip_prefix('/') {
            open.pop();
            // The end of a paragraph or poetry line is a space between
            // words; the end of a span (words of Jesus, "Lord") isn't.
            if closed.trim().eq_ignore_ascii_case("div") {
                add_words(&mut verses, &open, " ");
            }
            continue;
        }
        let class = attribute(tag, "class").unwrap_or_default();
        if class.split_whitespace().any(|class| class == "yv-v")
            && let Some(number) = attribute(tag, "v").and_then(leading_number)
        {
            verses.push(Verse {
                number,
                text: String::new(),
            });
        }
        if !tag.ends_with('/') {
            let left_out = class.split_whitespace().any(left_out);
            open.push(left_out || open.last().copied().unwrap_or(false));
        }
    }
    for verse in &mut verses {
        verse.text = squeeze_spaces(&verse.text);
    }
    verses.retain(|verse| !verse.text.is_empty());
    verses
}

/// Classes whose words aren't the verse's: the number label, footnotes,
/// cross references and headings (USFM's names).
fn left_out(class: &str) -> bool {
    matches!(
        class,
        "yv-vlbl"
            | "yv-n"
            | "yv-h"
            | "f"
            | "x"
            | "ms"
            | "mr"
            | "r"
            | "sp"
            | "s"
            | "s1"
            | "s2"
            | "s3"
    )
}

/// Adds `html`'s words to the last verse, unless the element they are in
/// is left out.
fn add_words(verses: &mut [Verse], open: &[bool], html: &str) {
    if open.last().copied().unwrap_or(false) {
        return;
    }
    if let Some(verse) = verses.last_mut() {
        verse.text.push_str(&decode_entities(html));
    }
}

/// The value of attribute `name` in a tag's inside, such as `span
/// class="yv-v" v="16"`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut search = tag;
    loop {
        let at = search.find(name)?;
        let before = search[..at].chars().last();
        let after = &search[at + name.len()..];
        if before.is_some_and(char::is_whitespace)
            && let Some(value) = after.strip_prefix("=\"")
        {
            return value.split('"').next();
        }
        search = after;
    }
}

/// The five escapes YouVersion's HTML uses, and numbered ones.
fn decode_entities(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find(';').filter(|end| *end <= 10);
        let named = end.and_then(|end| {
            let name = &rest[1..end];
            let character = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => name
                    .strip_prefix("#x")
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| {
                        name.strip_prefix('#')
                            .and_then(|number| number.parse().ok())
                    })
                    .and_then(char::from_u32),
            };
            character.map(|character| (character, end))
        });
        match named {
            Some((character, end)) => {
                decoded.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    decoded
}

/// Runs of spaces and line breaks as one space, without spaces before
/// closing punctuation that the markup's line breaks left there.
fn squeeze_spaces(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut squeezed = String::with_capacity(text.len());
    for word in words {
        let closes = word
            .chars()
            .next()
            .is_some_and(|first| matches!(first, ',' | '.' | ';' | ':' | '!' | '?' | '”' | '’'));
        if !squeezed.is_empty() && !(closes && word.chars().all(|c| !c.is_alphanumeric())) {
            squeezed.push(' ');
        }
        squeezed.push_str(word);
    }
    squeezed
}

/// The number a label starts with: 16 of "16" or "16-17".
fn leading_number(label: &str) -> Option<u16> {
    let digits: String = label
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok().filter(|number| *number > 0)
}

#[cfg(test)]
#[path = "../tests/unit/youversion_text.rs"]
mod tests;
