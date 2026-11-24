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
//! 3. else one of [`PRESETS`], in turn (violet, blue, red, green, then
//!    again). A section never gets the same color as a section right next
//!    to it, as long as a preset is left that differs from both neighbors.

use model::{Color, Item, title_key};
use std::collections::HashMap;

/// The colors given in turn to labels with no color (the owner's choice).
pub const PRESETS: [Color; 4] = [
    // Violet: the same as `SlideLabel::DEFAULT_COLOR`.
    Color::rgba(0x8B, 0x5C, 0xF6, 0xFF),
    // Blue.
    Color::rgba(0x3B, 0x82, 0xF6, 0xFF),
    // Red.
    Color::rgba(0xEF, 0x44, 0x44, 0xFF),
    // Green.
    Color::rgba(0x22, 0xC5, 0x5E, 0xFF),
];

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

/// Gives each name in `names` a preset, in turn, avoiding the colors of
/// the sections next to its sections.
fn assign_presets(deck: &mut Item, names: &[String]) {
    let mut next = 0;
    for (index, name) in names.iter().enumerate() {
        // Names after this one have no color yet, so they don't count.
        let neighbors = neighbor_colors(deck, name, &names[index + 1..]);
        let choice = (0..PRESETS.len())
            .map(|step| (next + step) % PRESETS.len())
            .find(|index| !neighbors.contains(&PRESETS[*index]))
            .unwrap_or(next % PRESETS.len());
        for slide in &mut deck.slides {
            if let Some(label) = &mut slide.label
                && title_key(&label.name) == *name
            {
                label.color = PRESETS[choice];
            }
        }
        next = choice + 1;
    }
}

/// The colors of the sections right before and after each section named
/// `name`, except sections named in `uncolored`. A slide without a label
/// separates sections, so it isn't a neighbor and neither is what comes
/// after it.
fn neighbor_colors(deck: &Item, name: &str, uncolored: &[String]) -> Vec<Color> {
    // Sections as (name, color), with `None` for unlabeled slides.
    let mut sections: Vec<Option<(String, Color)>> = Vec::new();
    for slide in &deck.slides {
        let section = slide
            .label
            .as_ref()
            .map(|label| (title_key(&label.name), label.color));
        let same_as_last = match (sections.last(), &section) {
            (Some(Some((last, _))), Some((current, _))) => last == current,
            _ => false,
        };
        if !same_as_last {
            sections.push(section);
        }
    }
    let mut colors = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        if section
            .as_ref()
            .is_some_and(|(section_name, _)| section_name == name)
        {
            for neighbor in [index.checked_sub(1), Some(index + 1)]
                .into_iter()
                .flatten()
            {
                if let Some(Some((neighbor_name, color))) = sections.get(neighbor)
                    && neighbor_name != name
                    && !uncolored.contains(neighbor_name)
                {
                    colors.push(*color);
                }
            }
        }
    }
    colors
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Slide, SlideLabel, SlideSize};

    fn deck(labels: &[(&str, Option<Color>)]) -> (Item, Vec<usize>) {
        let size = SlideSize::default();
        let mut uncolored = Vec::new();
        let slides = labels
            .iter()
            .enumerate()
            .map(|(index, (name, color))| {
                let mut slide = Slide::blank(size);
                if !name.is_empty() {
                    if color.is_none() {
                        uncolored.push(index);
                    }
                    slide.label = Some(SlideLabel {
                        name: (*name).into(),
                        color: color.unwrap_or(SlideLabel::DEFAULT_COLOR),
                    });
                }
                slide
            })
            .collect();
        (Item::deck("Song", size, slides), uncolored)
    }

    fn colors(deck: &Item) -> Vec<Option<Color>> {
        deck.slides
            .iter()
            .map(|slide| slide.label.as_ref().map(|label| label.color))
            .collect()
    }

    const ORANGE: Color = Color::rgba(0xF9, 0x73, 0x16, 0xFF);
    const VIOLET: Color = PRESETS[0];
    const BLUE: Color = PRESETS[1];
    const RED: Color = PRESETS[2];
    const GREEN: Color = PRESETS[3];

    #[test]
    fn presets_go_in_turn_and_repeat() {
        let (mut song, uncolored) = deck(&[
            ("Title", None),
            ("Verse 1", None),
            ("Chorus", None),
            ("Verse 2", None),
            ("Chorus", None),
            ("Bridge", None),
        ]);
        fill(std::slice::from_mut(&mut song), &[uncolored]);
        assert_eq!(
            colors(&song),
            [VIOLET, BLUE, RED, GREEN, RED, VIOLET].map(Some)
        );
    }

    #[test]
    fn neighbors_never_share_a_preset() {
        // Verse 1's turn would be blue, the color Chorus already has next
        // to it, so it gets the next one.
        let (mut song, uncolored) =
            deck(&[("Intro", None), ("Verse 1", None), ("Chorus", Some(BLUE))]);
        fill(std::slice::from_mut(&mut song), &[uncolored]);
        assert_eq!(colors(&song), [VIOLET, RED, BLUE].map(Some));
    }

    #[test]
    fn a_blank_slide_separates_sections() {
        let (mut song, uncolored) =
            deck(&[("Verse 1", Some(VIOLET)), ("", None), ("Verse 2", None)]);
        fill(std::slice::from_mut(&mut song), &[uncolored]);
        // Not next to Verse 1, so violet (its turn) is fine.
        assert_eq!(colors(&song), [Some(VIOLET), None, Some(VIOLET)]);
    }

    #[test]
    fn a_name_colored_elsewhere_in_the_song_or_import_keeps_that_color() {
        let (first, first_uncolored) = deck(&[
            ("Verse 1", Some(ORANGE)),
            ("Chorus 1", None),
            ("Verse 1", None),
        ]);
        let (second, second_uncolored) = deck(&[("Chorus 1", Some(GREEN)), ("Verse 1", None)]);
        let mut decks = [first, second];
        fill(&mut decks, &[first_uncolored, second_uncolored]);
        // Verse 1 from the same song, Chorus 1 from the other song.
        assert_eq!(colors(&decks[0]), [ORANGE, GREEN, ORANGE].map(Some));
        // Verse 1 is colored in the first song.
        assert_eq!(colors(&decks[1]), [GREEN, ORANGE].map(Some));
    }
}
