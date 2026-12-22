//! Reading what someone types to find verses: "John", "John 3",
//! "John 3:16", "John 3:16-18", or, within the book already shown, "3:16"
//! and "3". A range stays in one chapter, as YouVersion's passages do.

use crate::bible::Bible;
use crate::books::ENGLISH_BOOKS;

/// A place in the Bible that was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The book's USFM code, such as "JHN"; `None` when only numbers were
    /// typed, meaning the book already shown.
    pub book: Option<String>,
    /// The chapter, if one was typed.
    pub chapter: Option<u16>,
    /// The first and last verse, if any were typed. One verse is the same
    /// number twice.
    pub verses: Option<(u16, u16)>,
}

impl Reference {
    /// The reference with `current` as its book when none was typed.
    pub fn in_book(mut self, current: &str) -> Self {
        if self.book.is_none() {
            self.book = Some(current.to_owned());
        }
        self
    }
}

/// Where a verse is in a [`Bible`]: indexes into its books, the book's
/// chapters and the chapter's verses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VerseAt {
    /// The book's index.
    pub book: usize,
    /// The chapter's index in the book.
    pub chapter: usize,
    /// The verse's index in the chapter.
    pub verse: usize,
}

/// Reads `text` as a reference. `own_names` are the translation's book
/// names with their USFM codes, matched before the English ones. `None`
/// when the text isn't a reference, such as words to search for.
pub fn parse_reference(text: &str, own_names: &[(&str, &str)]) -> Option<Reference> {
    let text = text.trim();
    let (name, numbers) = split_numbers(text);
    let book = if name.is_empty() {
        None
    } else {
        Some(find_book(name, own_names)?.to_owned())
    };
    let (chapter, verses) = match numbers {
        "" if book.is_none() => return None,
        "" => (None, None),
        numbers => read_numbers(numbers)?,
    };
    Some(Reference {
        book,
        chapter,
        verses,
    })
}

/// The verses `reference` names in `bible`: a whole book, a chapter, or a
/// run of verses. Empty when the book isn't in it or a number is past the
/// end; a range running past the chapter's end stops there.
pub fn look_up(bible: &Bible, reference: &Reference) -> Vec<VerseAt> {
    let Some(code) = &reference.book else {
        return Vec::new();
    };
    let Some(book) = bible.books.iter().position(|book| &book.id == code) else {
        return Vec::new();
    };
    let chapters = &bible.books[book].chapters;
    let chosen: Vec<usize> = match reference.chapter {
        None => (0..chapters.len()).collect(),
        Some(number) => chapters
            .iter()
            .position(|chapter| chapter.number == number)
            .into_iter()
            .collect(),
    };
    chosen
        .into_iter()
        .flat_map(|chapter| {
            chapters[chapter]
                .verses
                .iter()
                .enumerate()
                .filter(|(_, verse)| {
                    reference
                        .verses
                        .is_none_or(|(first, last)| (first..=last).contains(&verse.number))
                })
                .map(move |(verse, _)| VerseAt {
                    book,
                    chapter,
                    verse,
                })
        })
        .collect()
}

/// Splits "1 John 3:16" into "1 John" and "3:16": the numbers are the
/// end of the text after the last letter (and an abbreviation's period).
fn split_numbers(text: &str) -> (&str, &str) {
    let start = text
        .char_indices()
        .rev()
        .find(|(_, character)| character.is_alphabetic())
        .map_or(0, |(index, character)| index + character.len_utf8());
    let numbers = text[start..].trim_start_matches('.');
    (text[..start].trim(), numbers.trim())
}

/// A typed chapter, and the first and last verse.
type Numbers = (Option<u16>, Option<(u16, u16)>);

/// Reads "3", "3:16" or "3:16-18" (with "." for ":" and any dash).
fn read_numbers(numbers: &str) -> Option<Numbers> {
    let numbers: String = numbers.chars().filter(|c| !c.is_whitespace()).collect();
    let numbers = numbers.replace(['–', '—', '‐'], "-");
    let Some((chapter, verses)) = numbers.split_once([':', '.']) else {
        return Some((Some(numbers.parse().ok()?), None));
    };
    let chapter = chapter.parse().ok()?;
    let (first, last) = match verses.split_once('-') {
        Some((first, last)) => (first.parse().ok()?, last.parse().ok()?),
        None => {
            let verse = verses.parse().ok()?;
            (verse, verse)
        }
    };
    (first <= last).then_some((Some(chapter), Some((first, last))))
}

/// The USFM code of the book `name` means: a whole name or abbreviation,
/// then the first book whose name starts with it.
fn find_book<'a>(name: &str, own_names: &[(&'a str, &'a str)]) -> Option<&'a str> {
    let typed = squeeze(name);
    if typed.is_empty() {
        return None;
    }
    let own: Vec<(&str, String)> = own_names
        .iter()
        .map(|(code, name)| (*code, squeeze(name)))
        .collect();
    let english = ENGLISH_BOOKS
        .iter()
        .flat_map(|book| book.names.iter().map(|name| (book.id, (*name).to_owned())));
    let every: Vec<(&str, String)> = own.into_iter().chain(english).collect();
    every
        .iter()
        .find(|(_, name)| *name == typed)
        .or_else(|| every.iter().find(|(_, name)| name.starts_with(&typed)))
        .map(|(code, _)| *code)
}

/// A name in lowercase without spaces or periods, so "1 Jn." is "1jn".
fn squeeze(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/reference.rs"]
mod tests;
