//! The library's fonts folder (ADR-0002): fonts that came inside files,
//! loaded beside the computer's own.

use crate::fonts::added_fonts_folder;
use cosmic_text::fontdb;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::SystemTime;

/// File endings of font files.
const FONT_ENDINGS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// Which of the folder's fonts one font database has, so files added
/// later (by opening a file that carries them) are loaded too.
#[derive(Debug, Default, Clone)]
pub(crate) struct AddedFonts {
    loaded: HashSet<PathBuf>,
    /// When the folder last changed, as last seen.
    seen_change: Option<SystemTime>,
}

impl AddedFonts {
    /// The folder's font files not handed out before: the first time all
    /// of them, then those added since. Cheap when the folder hasn't
    /// changed: only its date is read.
    pub(crate) fn new_files(&mut self) -> Vec<PathBuf> {
        let Some(folder) = added_fonts_folder() else {
            return Vec::new();
        };
        let changed = std::fs::metadata(&folder)
            .and_then(|found| found.modified())
            .ok();
        if changed.is_none() || changed == self.seen_change {
            return Vec::new();
        }
        self.seen_change = changed;
        font_files_in(&folder)
            .into_iter()
            .filter(|file| self.loaded.insert(file.clone()))
            .collect()
    }

    /// Forgets the files no longer there, removing their faces from
    /// `database`, so a font put back later is loaded again.
    pub(crate) fn forget_removed(&mut self, database: &mut fontdb::Database) {
        let removed: Vec<PathBuf> = self
            .loaded
            .iter()
            .filter(|file| !file.exists())
            .cloned()
            .collect();
        if removed.is_empty() {
            return;
        }
        let faces: Vec<fontdb::ID> = database
            .faces()
            .filter(
                |face| matches!(&face.source, fontdb::Source::File(path) if removed.contains(path)),
            )
            .map(|face| face.id)
            .collect();
        for face in faces {
            database.remove_face(face);
        }
        for file in &removed {
            self.loaded.remove(file);
        }
        self.seen_change = None;
    }

    /// Loads the folder's new font files (see [`Self::new_files`]) into
    /// `database`. Returns true if any were loaded.
    pub(crate) fn load_new(&mut self, database: &mut fontdb::Database) -> bool {
        load_files(database, &self.new_files())
    }
}

/// Loads `files` into `database`, logging the ones that can't be read.
/// Returns true if any were loaded.
pub(crate) fn load_files(database: &mut fontdb::Database, files: &[PathBuf]) -> bool {
    let mut loaded_any = false;
    for file in files {
        match database.load_font_file(file) {
            Ok(()) => loaded_any = true,
            Err(error) => {
                tracing::warn!(file = %file.display(), %error, "couldn't load an added font")
            }
        }
    }
    loaded_any
}

/// The font files in `folder`, by their endings.
pub fn font_files_in(folder: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ending| ending.to_str())
                    .is_some_and(|ending| {
                        FONT_ENDINGS
                            .iter()
                            .any(|known| known.eq_ignore_ascii_case(ending))
                    })
        })
        .collect();
    files.sort();
    files
}

#[cfg(test)]
#[path = "../tests/unit/added_fonts.rs"]
mod tests;
