//! Finding verses in a downloaded translation by their words. The verses
//! are put in a plain form once (lowercase, no punctuation), so each
//! search is a quick scan of that text in memory.

use crate::bible::Bible;
use crate::reference::VerseAt;

/// A translation's verses ready to search. Build it once per translation;
/// it holds about as much text as the translation.
#[derive(Debug, Clone, Default)]
pub struct WordIndex {
    verses: Vec<(VerseAt, String)>,
}

impl WordIndex {
    /// Puts every verse of `bible` in the plain form searches use.
    pub fn new(bible: &Bible) -> Self {
        let mut verses = Vec::new();
        for (book, contents) in bible.books.iter().enumerate() {
            for (chapter, chapter_contents) in contents.chapters.iter().enumerate() {
                for (verse, verse_contents) in chapter_contents.verses.iter().enumerate() {
                    let at = VerseAt {
                        book,
                        chapter,
                        verse,
                    };
                    verses.push((at, plain(&verse_contents.text)));
                }
            }
        }
        Self { verses }
    }

    /// The verses with every word of `words`, in any order: first those
    /// with the words together as typed, then the rest, each in Bible
    /// order. Case and punctuation don't matter. At most `limit`.
    pub fn search(&self, words: &str, limit: usize) -> Vec<VerseAt> {
        let phrase = plain(words);
        let wanted: Vec<String> = phrase
            .split_whitespace()
            .map(|word| format!(" {word} "))
            .collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        let phrase = format!(" {} ", phrase.trim());
        let mut together = Vec::new();
        let mut apart = Vec::new();
        for (at, text) in &self.verses {
            if text.contains(&phrase) {
                together.push(*at);
                if together.len() == limit {
                    break;
                }
            } else if apart.len() < limit && wanted.iter().all(|word| text.contains(word)) {
                apart.push(*at);
            }
        }
        together.extend(apart);
        together.truncate(limit);
        together
    }
}

/// `text` in lowercase, with each run of anything but letters, digits and
/// apostrophes as one space, and a space at each end so whole words can
/// be found as " word ".
fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len() + 2);
    plain.push(' ');
    for character in text.chars().flat_map(char::to_lowercase) {
        let kept = character.is_alphanumeric() || character == '\'' || character == '’';
        if kept {
            plain.push(if character == '’' { '\'' } else { character });
        } else if !plain.ends_with(' ') {
            plain.push(' ');
        }
    }
    if !plain.ends_with(' ') {
        plain.push(' ');
    }
    plain
}

#[cfg(test)]
#[path = "../tests/unit/search.rs"]
mod tests;
