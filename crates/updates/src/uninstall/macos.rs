//! Uninstalling on macOS: the `.app` is deleted.

use super::{can_change, start_removal};
use crate::UpdateError;
use std::path::{Path, PathBuf};

pub(super) fn find() -> Result<PathBuf, UpdateError> {
    let app = crate::install::macos::installed_app()?;
    can_change(app.parent().ok_or(UpdateError::NotInstalled)?)?;
    Ok(app)
}

pub(super) fn remove_after_exit(
    installed: &Path,
    remove: &[PathBuf],
    remove_if_empty: &[PathBuf],
) -> Result<(), UpdateError> {
    start_removal(installed, remove, remove_if_empty)
}
