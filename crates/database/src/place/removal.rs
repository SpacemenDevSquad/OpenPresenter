//! What uninstalling OpenPresenter removes of its library and settings
//! (ADR-0017): only its own files. A library the user put in a folder of
//! their own leaves that folder's other files alone.

use crate::paths::{FILE_NAME, MEDIA_FOLDER, WEB_FILES_FOLDER};
use crate::place::change::INCOMING;
use crate::place::location::Place;
use std::path::PathBuf;

/// The library's and the settings' files, to be removed with OpenPresenter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnFiles {
    /// Removed with everything in them.
    pub remove: Vec<PathBuf>,
    /// Removed afterwards, but only if nothing else is left in them.
    pub remove_if_empty: Vec<PathBuf>,
}

impl Place {
    /// Everything OpenPresenter keeps here: the settings folder (with the
    /// library, unless it was moved, and the backups made there), and a
    /// moved library's files. Backups in a folder the user chose are not
    /// included.
    pub fn own_files(&self) -> OwnFiles {
        let mut files = OwnFiles {
            remove: vec![self.default_folder().to_path_buf()],
            remove_if_empty: Vec::new(),
        };
        if let Some(folder) = self.chosen_folder()
            && !folder.starts_with(self.default_folder())
        {
            let database = [
                FILE_NAME.to_string(),
                format!("{FILE_NAME}-wal"),
                format!("{FILE_NAME}-shm"),
                format!("{FILE_NAME}-journal"),
            ];
            let folders = [MEDIA_FOLDER, WEB_FILES_FOLDER, INCOMING].map(String::from);
            files.remove.extend(
                database
                    .iter()
                    .chain(&folders)
                    .map(|name| folder.join(name)),
            );
            files.remove_if_empty.push(folder);
        }
        files
    }
}

#[cfg(test)]
#[path = "../../tests/unit/place/removal.rs"]
mod tests;
