//! Colors for imported slide labels whose ProPresenter group has none.
//!
//! ProPresenter keeps many group colors in its app-wide Groups list, which
//! isn't part of an exported song or playlist. So a group often has no
//! color in the file even though ProPresenter shows one. Such a label gets,
//! in this order:
//!
//! 1. the color of a group with the same name elsewhere in the same song;
//! 2. else the color of a group with the same name elsewhere in the same
//!    import (another song of the playlist or library import);
//! 3. else one of [`model::SlideLabel::PRESET_COLORS`], in turn (violet,
//!    blue, red, green, then again). A section never gets the same color as
//!    a section right next to it, as long as a preset is left that differs
//!    from both neighbors (see [`model::assign_preset_colors`]).

use model::{Color, Item, title_key};
use std::collections::HashMap;

/// The colors given in turn to labels with no color.
#[cfg(test)]
const PRESETS: [Color; 4] = model::SlideLabel::PRESET_COLORS;

/// Colors the labels listed in `uncolored` (for each deck in `decks`, the
/// numbers of its slides whose label has no color yet).
pub(crate) fn fill(decks: &mut [Item], uncolored: &[Vec<usize>]) {
    let missing = |deck: usize, slide: usize| {
        uncolored
            .get(deck)
            .is_some_and(|slides| slides.contains(&slide))
    };
    // Colors known anywhere in the import, by group name.
    let mut in_import: HashMap<String, Color> = HashMap::new();
    for (deck_index, deck) in decks.iter().enumerate() {
        for (slide_index, slide) in deck.slides.iter().enumerate() {
            if let Some(label) = &slide.label
                && !missing(deck_index, slide_index)
            {
                in_import
                    .entry(title_key(&label.name))
                    .or_insert(label.color);
            }
        }
    }

    for (deck_index, deck) in decks.iter_mut().enumerate() {
        let Some(slides) = uncolored
            .get(deck_index)
            .filter(|slides| !slides.is_empty())
        else {
            continue;
        };
        let mut in_song: HashMap<String, Color> = HashMap::new();
        for (slide_index, slide) in deck.slides.iter().enumerate() {
            if let Some(label) = &slide.label
                && !slides.contains(&slide_index)
            {
                in_song.entry(title_key(&label.name)).or_insert(label.color);
            }
        }
        // Names that need a preset, in the order they first appear.
        let mut unknown: Vec<String> = Vec::new();
        for &slide_index in slides {
            let Some(label) = deck
                .slides
                .get_mut(slide_index)
                .and_then(|slide| slide.label.as_mut())
            else {
                continue;
            };
            let key = title_key(&label.name);
            match in_song.get(&key).or_else(|| in_import.get(&key)) {
                Some(color) => label.color = *color,
                None => {
                    if !unknown.contains(&key) {
                        unknown.push(key);
                    }
                }
            }
        }
        // Order of first appearance in the slides, not in `uncolored`.
        unknown.sort_by_key(|key| {
            deck.slides.iter().position(|slide| {
                slide
                    .label
                    .as_ref()
                    .is_some_and(|label| title_key(&label.name) == *key)
            })
        });
        assign_presets(deck, &unknown);
    }
}

/// Gives each name in `names` a preset, in turn (see
/// [`model::assign_preset_colors`]).
fn assign_presets(deck: &mut Item, names: &[String]) {
    model::assign_preset_colors(&mut deck.slides, names);
}

#[cfg(test)]
#[path = "../tests/unit/colors.rs"]
mod tests;
