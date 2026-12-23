//! The verses chosen in the Bible Verses dialog, as a [`Passage`] to
//! import: its title ("John 3:16–18 (BSB)"), the translation's name as its
//! notice, and each verse with its number.

use crate::controller::library::verses::filling::PassageVerse;
use scripture::{Bible, VerseAt};

/// Verses chosen to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Passage {
    /// The deck's title, such as "John 3:16–18 (BSB)".
    pub(crate) title: String,
    /// The translation's name, kept as the deck's copyright.
    pub(crate) notice: String,
    pub(crate) verses: Vec<PassageVerse>,
}

/// The run of the list chosen after a click on row `clicked`: that row
/// alone, or with `extend` (Shift), from the row first clicked to it.
pub(crate) fn select(
    chosen: Option<(usize, usize)>,
    clicked: usize,
    extend: bool,
) -> (usize, usize) {
    match chosen {
        Some((anchor, _)) if extend => (anchor, clicked),
        _ => (clicked, clicked),
    }
}

/// `verses` of `bible`, in order, as a passage. The first verse of a new
/// chapter is numbered with its chapter ("4:1"). `None` when there are
/// none.
pub(crate) fn passage(bible: &Bible, verses: &[VerseAt]) -> Option<Passage> {
    let first = *verses.first()?;
    let last = *verses.last()?;
    let mut previous_chapter = None;
    let verses = verses
        .iter()
        .filter_map(|at| {
            let chapter = bible.books.get(at.book)?.chapters.get(at.chapter)?;
            let verse = chapter.verses.get(at.verse)?;
            let new_chapter = previous_chapter.is_some_and(|previous| previous != at.chapter);
            previous_chapter = Some(at.chapter);
            Some(PassageVerse {
                number: if new_chapter {
                    format!("{}:{}", chapter.number, verse.number)
                } else {
                    verse.number.to_string()
                },
                text: verse.text.clone(),
            })
        })
        .collect();
    let translation = &bible.translation;
    Some(Passage {
        title: format!(
            "{} ({})",
            reference(bible, first, last)?,
            translation.short_name
        ),
        notice: format!("{} ({})", translation.name, translation.short_name),
        verses,
    })
}

/// "John 3:16", "John 3:16–18" or "John 3:36–4:2", in the translation's
/// own book name.
pub(crate) fn reference(bible: &Bible, first: VerseAt, last: VerseAt) -> Option<String> {
    let book = bible.books.get(first.book)?;
    let place = |at: VerseAt| -> Option<(u16, u16)> {
        let chapter = bible.books.get(at.book)?.chapters.get(at.chapter)?;
        Some((chapter.number, chapter.verses.get(at.verse)?.number))
    };
    let (first_chapter, first_verse) = place(first)?;
    let (last_chapter, last_verse) = place(last)?;
    Some(if first == last {
        format!("{} {first_chapter}:{first_verse}", book.name)
    } else if first_chapter == last_chapter {
        format!("{} {first_chapter}:{first_verse}–{last_verse}", book.name)
    } else {
        format!(
            "{} {first_chapter}:{first_verse}–{last_chapter}:{last_verse}",
            book.name
        )
    })
}

/// `verses` without those that have no words. Some translations keep a
/// verse most others leave out (John 5:4) as an empty one; it is neither
/// listed nor imported.
pub(crate) fn with_words(bible: &Bible, mut verses: Vec<VerseAt>) -> Vec<VerseAt> {
    verses.retain(|at| {
        bible
            .books
            .get(at.book)
            .and_then(|book| book.chapters.get(at.chapter))
            .and_then(|chapter| chapter.verses.get(at.verse))
            .is_some_and(|verse| !verse.text.trim().is_empty())
    });
    verses
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/library/verses/passage.rs"]
mod tests;
