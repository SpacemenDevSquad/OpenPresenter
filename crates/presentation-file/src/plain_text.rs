//! A presentation from plain text.

use model::{Item, SlideSize};

/// Makes an item from plain text, with slides of `size`: a blank line
/// starts a new slide.
pub fn item_from_text(title: impl Into<String>, text: &str, size: SlideSize) -> Item {
    Item::deck(title, size, model::slides_from_text(text, size))
}
