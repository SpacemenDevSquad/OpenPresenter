//! Fonts carried in files (ADR-0002): the fonts a playlist, deck or
//! library uses that aren't bundled go inside it when saved, and the ones
//! this computer lacks go in the library's fonts folder when it is opened.

use crate::controller::Controller;
use crate::controller::window::show_error;
use presentation_file::PackedFont;
use std::path::Path;

/// The font files to carry for `families` (as [`model::font_families_used`]
/// lists them), and the families whose makers don't allow it. May scan the
/// system's fonts the first time (`slide_render::warm_font_index`).
pub(crate) fn fonts_to_carry(families: &[String]) -> (Vec<PackedFont>, Vec<String>) {
    if families
        .iter()
        .all(|family| slide_render::is_bundled(family))
    {
        return (Vec::new(), Vec::new());
    }
    let started = std::time::Instant::now();
    let carried = slide_render::fonts_to_carry(families);
    let fonts: Vec<PackedFont> = carried
        .files
        .into_iter()
        .map(|(name, bytes)| PackedFont { name, bytes })
        .collect();
    tracing::debug!(
        fonts = fonts.len(),
        left_out = carried.left_out.len(),
        elapsed_ms = started.elapsed().as_millis() as u64,
        "chose the fonts to carry"
    );
    (fonts, carried.left_out)
}

impl Controller {
    /// The fonts to carry for `families` (from
    /// [`model::font_families_used`]), saying which were left out. For
    /// saving and exporting by hand; autosaves only log it.
    pub(crate) fn fonts_of(&mut self, families: &[String]) -> Vec<PackedFont> {
        let (fonts, left_out) = fonts_to_carry(families);
        self.say_fonts_left_out(left_out);
        fonts
    }

    /// Says once per run which fonts were left out of a saved file because
    /// their makers don't allow sharing them.
    pub(crate) fn say_fonts_left_out(&mut self, left_out: Vec<String>) {
        let new: Vec<String> = left_out
            .into_iter()
            .filter(|family| self.fonts_left_out.insert(family.clone()))
            .collect();
        if !new.is_empty() {
            show_error(
                "Some fonts weren't included",
                &format!(
                    "{} can't be shared. Computers without {} show Noto Sans instead.",
                    new.join(", "),
                    if new.len() == 1 { "it" } else { "them" }
                ),
            );
        }
    }

    /// Puts the fonts a file carried that this computer lacks in the
    /// library's fonts folder (ADR-0002), so its slides look as they did.
    /// Fonts it has already (bundled, installed or in the folder) are
    /// skipped.
    pub(crate) fn store_fonts(&mut self, fonts: &[PackedFont]) {
        if fonts.is_empty() {
            return;
        }
        let Ok(folder) = database::fonts_folder() else {
            return;
        };
        let started = std::time::Instant::now();
        let mut added = Vec::new();
        for font in fonts {
            let missing = slide_render::missing_families(&font.bytes);
            if missing.is_empty() {
                continue;
            }
            match write_font(&folder, font) {
                Ok(()) => {
                    tracing::info!(font = font.name, families = ?missing, "added a font");
                    added.push(font.bytes.clone());
                }
                Err(error) => show_error(
                    &format!("Couldn't add the font {}", font.name),
                    &error.to_string(),
                ),
            }
        }
        tracing::debug!(
            fonts = fonts.len(),
            added = added.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "checked the fonts a file carried"
        );
        if !added.is_empty() {
            self.fonts_added(added);
        }
    }

    /// New fonts are in the folder: the font picker gets them, and lists
    /// the families again next time the Edit tab opens.
    pub(crate) fn fonts_added(&mut self, fonts: Vec<Vec<u8>>) {
        crate::window::fonts::register(fonts);
        if !self.editor.loading_fonts {
            self.editor.font_families = None;
        }
    }
}

/// Writes `font` into `folder` under its own name, or with a number added
/// if another font has that name already ("Sans 2.ttf"). Written under a
/// temporary name first, so a half-written font is never loaded.
fn write_font(folder: &Path, font: &PackedFont) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let name = Path::new(&font.name);
    // Never outside the folder, whatever the file says.
    let stem = name
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "Font".to_string());
    let ending = name
        .extension()
        .map(|ending| ending.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ttf".to_string());
    let target = (1..)
        .map(|number| {
            folder.join(match number {
                1 => format!("{stem}.{ending}"),
                _ => format!("{stem} {number}.{ending}"),
            })
        })
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| folder.join(format!("{stem}.{ending}")));
    let partial = folder.join(format!(".{stem}.partial"));
    std::fs::write(&partial, &font.bytes)?;
    std::fs::rename(&partial, &target)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/media/fonts.rs"]
mod tests;
