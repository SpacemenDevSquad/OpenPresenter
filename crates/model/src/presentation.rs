//! What is in a show.

use crate::color::Color;
use crate::defaults::{DEFAULT_FADE_MS, MAX_FADE_MS};
use crate::frame::SlideSize;
use crate::library::DeckInfo;
use crate::slides::slide::Slide;
use serde::{Deserialize, Serialize};

/// One entry of a presentation (playlist): a deck, or a divider.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Item {
    /// The deck's title, or the divider's text.
    pub title: String,
    /// The item's slides, in order. A divider has none.
    pub slides: Vec<Slide>,
    /// Deck or divider.
    pub kind: ItemKind,
    /// The size the deck's slides are designed at (ADR-0005). Each deck
    /// has its own; a screen of another shape shows black bars.
    pub slide_size: SlideSize,
    /// How long the fade into one of this deck's slides takes, in
    /// milliseconds; `None` for [`DEFAULT_FADE_MS`].
    pub fade_ms: Option<u32>,
    /// The song's author, copyright and CCLI number (empty for most decks
    /// that aren't songs).
    pub info: DeckInfo,
}

/// What an [`Item`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ItemKind {
    /// A deck (or any group of slides).
    #[default]
    Deck,
    /// A divider: a colored bar with large text that splits the playlist
    /// into sections. It has no slides and never goes live.
    Divider {
        /// The bar's color.
        color: Color,
    },
}

impl Item {
    /// A deck with these slides, made for slides of `slide_size`, with the
    /// default fade.
    pub fn deck(title: impl Into<String>, slide_size: SlideSize, slides: Vec<Slide>) -> Self {
        Self {
            title: title.into(),
            slides,
            kind: ItemKind::Deck,
            slide_size,
            fade_ms: None,
            info: DeckInfo::default(),
        }
    }

    /// A divider with this text and bar color.
    pub fn divider(title: impl Into<String>, color: Color) -> Self {
        Self {
            title: title.into(),
            slides: Vec::new(),
            kind: ItemKind::Divider { color },
            slide_size: SlideSize::default(),
            fade_ms: None,
            info: DeckInfo::default(),
        }
    }

    /// The fade into this deck's slides, in milliseconds.
    pub fn fade(&self) -> u32 {
        self.fade_ms.unwrap_or(DEFAULT_FADE_MS).min(MAX_FADE_MS)
    }

    /// True for a divider.
    pub fn is_divider(&self) -> bool {
        matches!(self.kind, ItemKind::Divider { .. })
    }
}

/// A whole presentation, such as a Sunday service: items in order.
///
/// Self-contained by design: everything needed to show it is inside, so a
/// saved `.opp` file can be copied to another computer. (Fonts are the
/// exception: a system font missing on the other computer is drawn in
/// [`DEFAULT_FONT_FAMILY`](crate::DEFAULT_FONT_FAMILY).)
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Presentation {
    /// Items in running order.
    pub items: Vec<Item>,
}

impl Presentation {
    /// Every slide of every item, in running order. Live control (next,
    /// previous, go to slide N) counts slides in this order.
    pub fn slides(&self) -> impl Iterator<Item = &Slide> {
        self.items.iter().flat_map(|item| &item.slides)
    }

    /// Every slide with the deck it belongs to, in running order.
    pub fn slides_with_decks(&self) -> impl Iterator<Item = (&Slide, &Item)> {
        self.items
            .iter()
            .flat_map(|item| item.slides.iter().map(move |slide| (slide, item)))
    }

    /// Total number of slides across all items.
    pub fn slide_count(&self) -> usize {
        self.items.iter().map(|item| item.slides.len()).sum()
    }
}

#[cfg(test)]
#[path = "../tests/unit/presentation.rs"]
mod tests;
