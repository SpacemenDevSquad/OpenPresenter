//! A folder of its own for each conversion.

use crate::PptxError;
use std::path::{Path, PathBuf};

/// A folder for the conversion, removed (with everything in it) when
/// dropped.
pub(crate) struct TempFolder(PathBuf);

impl TempFolder {
    /// A new folder in the system's temporary folder. Folders left by an
    /// import that never finished (OpenPresenter crashed or was force-quit)
    /// are removed first.
    pub(crate) fn new() -> Result<Self, PptxError> {
        let parent = std::env::temp_dir();
        remove_leftovers(&parent, LEFTOVER_AGE);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = parent.join(format!("{FOLDER_PREFIX}{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|source| PptxError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(Self(path))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

/// The start of every conversion folder's name.
pub(crate) const FOLDER_PREFIX: &str = "openpresenter-pptx-";

/// A conversion folder older than this was left behind: no conversion
/// takes this long (each app stops after 15 minutes at most).
pub(crate) const LEFTOVER_AGE: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Removes conversion folders in `parent` last changed more than `age`
/// ago. Younger ones may belong to an import still running (here or in
/// another OpenPresenter), so they are left alone.
pub(crate) fn remove_leftovers(parent: &Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let is_ours = entry
            .file_name()
            .to_string_lossy()
            .starts_with(FOLDER_PREFIX);
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|elapsed| elapsed > age);
        if is_ours && old {
            match std::fs::remove_dir_all(entry.path()) {
                Ok(()) => {
                    tracing::info!(folder = %entry.path().display(), "removed a leftover conversion folder")
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't remove a leftover conversion folder")
                }
            }
        }
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
