//! Where the library, its media and its settings are kept.

use crate::error::DbError;
use std::path::PathBuf;

/// File name of the database inside the settings folder.
pub const FILE_NAME: &str = "openpresenter.db";

/// Where the database lives on this OS: the OpenPresenter settings folder.
pub fn default_path() -> Result<PathBuf, DbError> {
    settings_folder()
        .map(|folder| folder.join(FILE_NAME))
        .ok_or(DbError::NoSettingsFolder)
}

/// The media folder (ADR-0011): video files, each once, named by
/// fingerprint, next to the database. Both apps read it; the operator
/// writes it.
pub fn media_folder() -> Result<PathBuf, DbError> {
    settings_folder()
        .map(|folder| folder.join("media"))
        .ok_or(DbError::NoSettingsFolder)
}

#[cfg(target_os = "macos")]
fn settings_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(PathBuf::from(home).join("Library/Application Support/OpenPresenter"))
}

#[cfg(target_os = "windows")]
fn settings_folder() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(app_data).join("OpenPresenter"))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn settings_folder() -> Option<PathBuf> {
    // XDG Base Directory spec: XDG_CONFIG_HOME if set and absolute, else
    // ~/.config.
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
            Some(PathBuf::from(home).join(".config"))
        })?;
    Some(base.join("openpresenter"))
}
