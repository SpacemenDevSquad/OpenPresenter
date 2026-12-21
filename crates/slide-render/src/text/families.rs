//! The fonts there are, and the weights they have.

use crate::added_fonts;
use crate::fonts::{BUNDLED_FAMILIES, DEFAULT_FAMILY};
use crate::renderer::SlideRenderer;
use cosmic_text::{FontSystem, fontdb};

impl SlideRenderer {
    /// True if `family` is bundled or installed on this computer. May load
    /// the system fonts (once), which can take a moment.
    pub fn has_family(&mut self, family: &str) -> bool {
        self.resolve_family(family) == family || family.eq_ignore_ascii_case(DEFAULT_FAMILY)
    }

    /// The family name to draw `family` with: itself if it's bundled or
    /// installed, otherwise [`DEFAULT_FAMILY`]. Loads the system fonts the
    /// first time a family isn't bundled.
    pub(crate) fn resolve_family(&mut self, family: &str) -> String {
        if let Some(found) = find_family(self.font_system.db(), family) {
            return found;
        }
        // Fonts that came inside files since the last look (ADR-0002).
        let added = self.added_fonts.new_files();
        if !added.is_empty() {
            // `db_mut` also forgets cosmic-text's cached font matches.
            added_fonts::load_files(self.font_system.db_mut(), &added);
            if let Some(found) = find_family(self.font_system.db(), family) {
                return found;
            }
        }
        if !self.system_fonts_loaded {
            self.system_fonts_loaded = true;
            let started = std::time::Instant::now();
            // `db_mut` also forgets cosmic-text's cached font matches.
            self.font_system.db_mut().load_system_fonts();
            tracing::debug!(
                elapsed_ms = started.elapsed().as_millis() as u64,
                faces = self.font_system.db().len(),
                "loaded system fonts"
            );
            if let Some(found) = find_family(self.font_system.db(), family) {
                return found;
            }
        }
        DEFAULT_FAMILY.to_string()
    }
}

/// A font family and the weights it can draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily {
    /// The family's name, such as "Montserrat".
    pub name: String,
    /// The weights it has, among 100, 200, … 900, in order. A variable
    /// font has every weight its weight axis covers; other fonts only the
    /// weights of their own files (Comic Sans: 400 and 700).
    pub weights: Vec<u16>,
}

/// Every font family: the bundled ones first (in [`BUNDLED_FAMILIES`]
/// order), then the ones installed on this computer or in the library's
/// fonts folder, sorted. Scans the
/// system fonts and reads each family's weights, which takes a moment:
/// call it off the UI thread.
pub fn font_families() -> Vec<FontFamily> {
    // The shared list, which saving and opening files use too (ADR-0002).
    let database = crate::carried_fonts::index::with_index(fontdb::Database::clone);
    let faces: Vec<(String, fontdb::ID, fontdb::Weight)> = database
        .faces()
        .filter_map(|face| {
            let (name, _) = face.families.first()?;
            // Names starting with "." are hidden system fonts on macOS.
            (!name.starts_with('.')).then(|| (name.clone(), face.id, face.weight))
        })
        .collect();
    let mut font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), database);

    let mut families: Vec<FontFamily> = Vec::new();
    for (name, id, weight) in faces {
        let face_weights = match font_system.get_font(id, weight) {
            Some(font) => weights_of(&font, weight.0),
            None => continue,
        };
        match families.iter_mut().find(|family| family.name == name) {
            Some(family) => {
                family.weights.extend(face_weights);
                family.weights.sort_unstable();
                family.weights.dedup();
            }
            None => families.push(FontFamily {
                name,
                weights: face_weights,
            }),
        }
    }
    let order = |family: &FontFamily| {
        let bundled = BUNDLED_FAMILIES
            .iter()
            .position(|bundled| *bundled == family.name)
            .unwrap_or(usize::MAX);
        (bundled, family.name.to_lowercase())
    };
    families.sort_by_key(order);
    families
}

/// The weights (100 … 900) one font file can draw: its weight axis's whole
/// range for a variable font, otherwise its own weight (rounded to the
/// nearest hundred).
fn weights_of(font: &cosmic_text::Font, weight: u16) -> Vec<u16> {
    const WEIGHT_AXIS: u32 = u32::from_be_bytes(*b"wght");
    let axis = font
        .as_swash()
        .variations()
        .find(|axis| axis.tag() == WEIGHT_AXIS);
    match axis {
        Some(axis) => (1..=9)
            .map(|step| step * 100)
            .filter(|weight| {
                let weight = f32::from(*weight);
                weight >= axis.min_value() - 0.5 && weight <= axis.max_value() + 0.5
            })
            .collect(),
        None => vec![(((weight + 50) / 100) * 100).clamp(100, 900)],
    }
}

/// The weight nearest to `weight` among `weights` (the lighter one when two
/// are equally near); `weight` itself if `weights` is empty.
pub fn nearest_weight(weights: &[u16], weight: u16) -> u16 {
    weights
        .iter()
        .copied()
        .min_by_key(|candidate| (candidate.abs_diff(weight), *candidate))
        .unwrap_or(weight)
}

/// The exact family name in `database` that matches `family`, ignoring
/// capitals.
fn find_family(database: &fontdb::Database, family: &str) -> Option<String> {
    database.faces().find_map(|face| {
        face.families
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(family))
            .map(|(name, _)| name.clone())
    })
}

#[cfg(test)]
#[path = "../../tests/unit/text/families.rs"]
mod tests;
