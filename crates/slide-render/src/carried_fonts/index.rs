//! One list of every font this computer has, shared by everything that
//! asks which fonts are where (ADR-0002): the bundled ones, the system's,
//! and the library's fonts folder.

use crate::added_fonts::AddedFonts;
use crate::fonts;
use cosmic_text::fontdb;
use std::sync::{Mutex, PoisonError};

struct FontIndex {
    database: fontdb::Database,
    added: AddedFonts,
}

/// Made the first time it is needed, since scanning the system's fonts
/// takes a moment (ADR-0002: never at startup).
static INDEX: Mutex<Option<FontIndex>> = Mutex::new(None);

/// Runs `look` on the list of every font, making it first if needed and
/// adding fonts put in the library's fonts folder since. The first call
/// scans the system's fonts: call it off the UI thread when possible.
pub(crate) fn with_index<T>(look: impl FnOnce(&fontdb::Database) -> T) -> T {
    let mut index = INDEX.lock().unwrap_or_else(PoisonError::into_inner);
    let index = index.get_or_insert_with(|| {
        let started = std::time::Instant::now();
        let mut database = fontdb::Database::new();
        fonts::load_bundled(&mut database);
        database.load_system_fonts();
        tracing::debug!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            faces = database.len(),
            "listed this computer's fonts"
        );
        FontIndex {
            database,
            added: AddedFonts::default(),
        }
    });
    index.added.load_new(&mut index.database);
    look(&index.database)
}

/// Makes the list of every font now, so saving and opening files that
/// carry fonts needn't wait for it. Call it off the UI thread.
pub fn warm_font_index() {
    with_index(|_| ());
}

/// Forgets fonts deleted from the library's fonts folder (by a purge), so
/// opening a file that carries one puts it back.
pub fn forget_removed_fonts() {
    let mut index = INDEX.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(index) = index.as_mut() {
        index.added.forget_removed(&mut index.database);
    }
}

/// The families in a font file (`bytes`) that this computer doesn't have:
/// not bundled, installed or in the library's fonts folder. Empty when the
/// file isn't needed here. A file that can't be read has none.
pub fn missing_families(bytes: &[u8]) -> Vec<String> {
    let families = font_file_families(bytes);
    with_index(|database| {
        families
            .into_iter()
            .filter(|family| !has_family(database, family))
            .collect()
    })
}

/// The family names of every face in a font file (`bytes`); none if it
/// can't be read as one.
pub fn font_file_families(bytes: &[u8]) -> Vec<String> {
    let mut database = fontdb::Database::new();
    database.load_font_data(bytes.to_vec());
    let mut families: Vec<String> = Vec::new();
    for face in database.faces() {
        if let Some((name, _)) = face.families.first()
            && !families.contains(name)
        {
            families.push(name.clone());
        }
    }
    families
}

/// Whether `database` has a face of `family` (ignoring capitals).
pub(crate) fn has_family(database: &fontdb::Database, family: &str) -> bool {
    database.faces().any(|face| {
        face.families
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(family))
    })
}

#[cfg(test)]
#[path = "../../tests/unit/carried_fonts/index.rs"]
mod tests;
