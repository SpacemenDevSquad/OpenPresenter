//! Choosing the font files a playlist, deck or library carries (ADR-0002):
//! those of the families its slides use that aren't bundled, so it looks
//! the same on another computer.

use crate::carried_fonts::index::with_index;
use crate::carried_fonts::permission::may_carry;
use crate::carried_fonts::system::came_with_system;
use crate::fonts::is_bundled;
use cosmic_text::fontdb;
use std::path::PathBuf;

/// The fonts to carry, and the families left out.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FontsToCarry {
    /// Each font file once: its name, such as `Avenir.ttc`, and its bytes.
    pub files: Vec<(String, Vec<u8>)>,
    /// Families whose makers don't let them be passed on, by name.
    pub left_out: Vec<String>,
}

/// The font files of `families` (as [`model::font_families_used`] lists
/// them): every face of each family this computer has, but not the bundled
/// families, fonts that came with the system, or fonts whose makers don't
/// allow it (those families are in [`FontsToCarry::left_out`]). Families
/// this computer doesn't have are skipped. May scan the system's fonts the
/// first time ([`crate::warm_font_index`]).
pub fn fonts_to_carry(families: &[String]) -> FontsToCarry {
    let wanted: Vec<&String> = families
        .iter()
        .filter(|family| !is_bundled(family))
        .collect();
    if wanted.is_empty() {
        return FontsToCarry::default();
    }
    // Which files, then read them without holding the list.
    let faces: Vec<(&String, Vec<(PathBuf, u32)>)> = with_index(|database| {
        wanted
            .iter()
            .map(|family| (*family, faces_of(database, family)))
            .collect()
    });
    let mut carried = FontsToCarry::default();
    let mut read: Vec<PathBuf> = Vec::new();
    for (family, faces) in faces {
        let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
        let mut allowed = true;
        for (file, index) in faces {
            if came_with_system(&file) {
                continue;
            }
            let bytes = match files.iter().find(|(known, _)| *known == file) {
                Some((_, bytes)) => bytes.clone(),
                None if read.contains(&file) => continue,
                None => match std::fs::read(&file) {
                    Ok(bytes) => {
                        files.push((file.clone(), bytes.clone()));
                        bytes
                    }
                    Err(error) => {
                        tracing::warn!(file = %file.display(), %error, "couldn't read a font to carry");
                        continue;
                    }
                },
            };
            allowed &= may_carry(&bytes, index);
        }
        if !allowed {
            carried.left_out.push(family.clone());
            continue;
        }
        for (file, bytes) in files {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            read.push(file);
            carried.files.push((name, bytes));
        }
    }
    carried
}

/// Every face of `family` that is in a file: its file and index there.
fn faces_of(database: &fontdb::Database, family: &str) -> Vec<(PathBuf, u32)> {
    database
        .faces()
        .filter(|face| {
            face.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
        })
        .filter_map(|face| match &face.source {
            fontdb::Source::File(path) => Some((path.clone(), face.index)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/carried_fonts/carry.rs"]
mod tests;
