//! Slide labels, and the sections they make.

use crate::color::Color;
use crate::library::title_key;
use crate::slides::slide::Slide;
use serde::{Deserialize, Serialize};

/// A slide's section label and color. Consecutive slides of a deck with the
/// same label form a section: the first shows the label, all show the color.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlideLabel {
    /// The label, such as "Verse 1".
    pub name: String,
    /// The section's color.
    pub color: Color,
}

impl SlideLabel {
    /// The color a new label starts with: the logo violet.
    pub const DEFAULT_COLOR: Color = Color::rgb(0x8B, 0x5C, 0xF6);

    /// The colors imports give sections, in turn (the owner's choice):
    /// violet (the default), blue, red and green. See
    /// [`assign_preset_colors`].
    pub const PRESET_COLORS: [Color; 4] = [
        Color::rgba(0x8B, 0x5C, 0xF6, 0xFF),
        Color::rgba(0x3B, 0x82, 0xF6, 0xFF),
        Color::rgba(0xEF, 0x44, 0x44, 0xFF),
        Color::rgba(0x22, 0xC5, 0x5E, 0xFF),
    ];
}

/// For each of `slides`, whether it starts a section: it has a label, and
/// the slide before it (in the same deck) doesn't have the same one. Only
/// those slides show the label's text.
pub fn section_starts(slides: &[Slide]) -> Vec<bool> {
    slides
        .iter()
        .enumerate()
        .map(|(index, slide)| {
            slide.label.is_some() && (index == 0 || slides[index - 1].label != slide.label)
        })
        .collect()
}

/// Gives each section name in `names` (as [`title_key`]s, in order) one of
/// [`SlideLabel::PRESET_COLORS`] in turn, on every slide of `slides` with
/// that label. A name skips a preset that a section right next to one of
/// its sections already has, as long as another preset is left, so
/// neighbors never share a color. Names later in `names` don't count as
/// neighbors yet (they have no color). Imports use this for sections that
/// have no color of their own.
pub fn assign_preset_colors(slides: &mut [Slide], names: &[String]) {
    let presets = SlideLabel::PRESET_COLORS;
    let mut next = 0;
    for (index, name) in names.iter().enumerate() {
        let neighbors = neighbor_colors(slides, name, &names[index + 1..]);
        let choice = (0..presets.len())
            .map(|step| (next + step) % presets.len())
            .find(|index| !neighbors.contains(&presets[*index]))
            .unwrap_or(next % presets.len());
        for slide in slides.iter_mut() {
            if let Some(label) = &mut slide.label
                && title_key(&label.name) == *name
            {
                label.color = presets[choice];
            }
        }
        next = choice + 1;
    }
}

/// The colors of the sections right before and after each section named
/// `name`, except sections named in `uncolored`. A slide without a label
/// separates sections, so it isn't a neighbor and neither is what comes
/// after it.
fn neighbor_colors(slides: &[Slide], name: &str, uncolored: &[String]) -> Vec<Color> {
    // Sections as (name, color), with `None` for unlabeled slides.
    let mut sections: Vec<Option<(String, Color)>> = Vec::new();
    for slide in slides {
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
#[path = "../../tests/unit/slides/labels.rs"]
mod tests;
