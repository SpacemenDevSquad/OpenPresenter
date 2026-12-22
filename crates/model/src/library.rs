//! What the library keeps.

use crate::frame::SlideSize;
use crate::presentation::{Item, ItemKind};
use crate::slides::slide::Slide;
use serde::{Deserialize, Serialize};

/// Song details kept with a deck (ADR-0007): who wrote it, its copyright
/// line and its CCLI song number. Never shown on the projector yet; CCLI
/// reporting and lyric footers can use them later.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct DeckInfo {
    /// Author(s), as one line, e.g. "John Newton".
    pub author: String,
    /// The copyright line, e.g. "Public Domain" or "2004 worshiptogether.com songs".
    pub copyright: String,
    /// The CCLI song number, or `None`.
    pub ccli_number: Option<u32>,
}

impl DeckInfo {
    /// True when nothing is filled in.
    pub fn is_empty(&self) -> bool {
        self.author.is_empty() && self.copyright.is_empty() && self.ccli_number.is_none()
    }
}

/// A deck in the library (ADR-0004).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LibraryDeck {
    /// Deck title. Two decks whose [`title_key`]s match count as the same
    /// deck.
    pub title: String,
    /// Category name, or `None` for no category.
    pub category: Option<String>,
    /// The size the deck's slides are designed at.
    pub slide_size: SlideSize,
    /// The deck's slides, in order.
    pub slides: Vec<Slide>,
    /// The transition into each of its slides (ADR-0005).
    pub transition: crate::transitions::Transition,
    /// Author, copyright and CCLI number.
    pub info: DeckInfo,
}

impl LibraryDeck {
    /// The deck as a presentation item, with its own slide size and
    /// transition
    /// (its category isn't part of it).
    pub fn to_item(&self) -> Item {
        Item {
            title: self.title.clone(),
            kind: ItemKind::Deck,
            slides: self.slides.clone(),
            slide_size: self.slide_size,
            transition: self.transition,
            info: self.info.clone(),
        }
    }

    /// A presentation item as a library deck (no category yet). `None` for
    /// a divider.
    pub fn from_item(item: &Item) -> Option<Self> {
        (!item.is_divider()).then(|| Self {
            title: item.title.clone(),
            category: None,
            slide_size: item.slide_size,
            slides: item.slides.clone(),
            transition: item.transition,
            info: item.info.clone(),
        })
    }
}

/// A whole library, as exported to and imported from `.oplib` files.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Library {
    /// Every category, including empty ones.
    pub categories: Vec<String>,
    /// Every deck.
    pub decks: Vec<LibraryDeck>,
}

/// The title for a duplicate of `title`: `Title [1]`, or the next number
/// for which `taken` is false. Duplicating `Title [1]` gives `Title [2]`
/// (not `Title [1] [1]`).
pub fn duplicate_title(title: &str, taken: impl Fn(&str) -> bool) -> String {
    let title = title.trim();
    let base = match title
        .strip_suffix(']')
        .and_then(|rest| rest.rsplit_once(" ["))
    {
        Some((base, number))
            if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) =>
        {
            base
        }
        _ => title,
    };
    (1..)
        .map(|number| format!("{base} [{number}]"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| format!("{base} [1]"))
}

/// The form of a title used to decide whether two decks are the same:
/// lowercase, with runs of spaces collapsed and the ends trimmed. "Amazing
/// Grace" and " amazing   grace" give the same key.
pub fn title_key(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
#[path = "../tests/unit/library.rs"]
mod tests;
