//! Uninstalling on Linux: the AppImage is deleted.

use super::{can_change, start_removal};
use crate::UpdateError;
use std::path::{Path, PathBuf};

pub(super) fn find() -> Result<PathBuf, UpdateError> {
    // An AppImage knows its own file through APPIMAGE.
    let installed = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .ok_or(UpdateError::NotInstalled)?;
    can_change(installed.parent().ok_or(UpdateError::NotInstalled)?)?;
    Ok(installed)
}

pub(super) fn remove_after_exit(
    installed: &Path,
    remove: &[PathBuf],
    remove_if_empty: &[PathBuf],
) -> Result<(), UpdateError> {
    start_removal(installed, remove, remove_if_empty)
}
