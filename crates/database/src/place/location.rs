//! Which folder the library is in.
//!
//! The database can't say where it is itself, so a small text file in the
//! settings folder does. Without it, the library is in the settings folder.
//! Both apps find the library this way.

use crate::error::DbError;
use crate::paths::{FILE_NAME, settings_folder};
use std::path::{Path, PathBuf};

/// The text file with the chosen folder's path.
const LOCATION_FILE: &str = "library-folder.txt";

/// The library's own folder inside the one the user picks, so its files
/// never mix with theirs.
const LIBRARY_FOLDER: &str = "OpenPresenter Library";

/// The settings folder of this user, and where their library is.
pub struct Place {
    settings: PathBuf,
}

impl Place {
    /// This user's.
    pub fn here() -> Result<Self, DbError> {
        settings_folder()
            .map(Self::at)
            .ok_or(DbError::NoSettingsFolder)
    }

    pub(crate) fn at(settings: PathBuf) -> Self {
        Self { settings }
    }

    /// The settings folder, where the library is unless another was chosen.
    pub fn default_folder(&self) -> &Path {
        &self.settings
    }

    /// The folder chosen instead of the default one.
    pub fn chosen_folder(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.settings.join(LOCATION_FILE)).ok()?;
        let path = text.trim_end_matches(['\r', '\n']);
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    /// The folder the library is in.
    pub fn folder(&self) -> PathBuf {
        self.chosen_folder()
            .unwrap_or_else(|| self.settings.clone())
    }

    /// The chosen folder, if there is no library in it: its drive isn't
    /// connected, or it was moved or deleted.
    pub fn missing_folder(&self) -> Option<PathBuf> {
        self.chosen_folder().filter(|folder| !holds_library(folder))
    }

    /// Looks for the library in `folder` from now on (the default one:
    /// the settings folder). Only while neither app has it open.
    pub fn choose(&self, folder: &Path) -> Result<(), DbError> {
        let file = self.settings.join(LOCATION_FILE);
        let failed = |source| DbError::File {
            path: file.clone(),
            source,
        };
        if folder == self.settings {
            return match std::fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(failed(error)),
                _ => Ok(()),
            };
        }
        let text = folder
            .to_str()
            .ok_or_else(|| failed(std::io::Error::other("the folder's name can't be written")))?;
        std::fs::create_dir_all(&self.settings).map_err(failed)?;
        // Written aside, then renamed: never half a path.
        let partial = file.with_extension("partial");
        std::fs::write(&partial, text).map_err(failed)?;
        std::fs::rename(&partial, &file).map_err(failed)
    }

    /// The folder a library goes in when the user picks `picked`: that one
    /// if it is a library's folder already, else one of its own inside it.
    pub fn library_folder_in(&self, picked: &Path) -> PathBuf {
        if picked == self.settings
            || holds_library(picked)
            || picked
                .file_name()
                .is_some_and(|name| name == LIBRARY_FOLDER)
        {
            picked.to_path_buf()
        } else {
            picked.join(LIBRARY_FOLDER)
        }
    }
}

/// Whether there is a library in `folder`.
pub(crate) fn holds_library(folder: &Path) -> bool {
    folder.join(FILE_NAME).is_file()
}

#[cfg(test)]
#[path = "../../tests/unit/place/location.rs"]
mod tests;
