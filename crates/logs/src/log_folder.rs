//! Where logs are kept, and what they are called.

use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const LOG_SUFFIX: &str = ".log";

pub(crate) const CRASH_SUFFIX: &str = "_crash.txt";

pub(crate) const RUNNING_SUFFIX: &str = ".running";

/// The system's folder for OpenPresenter's logs: `~/Library/Logs/OpenPresenter`
/// on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on
/// Windows, `$XDG_STATE_HOME/openpresenter/logs` (normally
/// `~/.local/state/openpresenter/logs`) elsewhere. `None` if the home folder
/// isn't known.
#[cfg(target_os = "macos")]
pub fn folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(PathBuf::from(home).join("Library/Logs/OpenPresenter"))
}

/// The system's folder for OpenPresenter's logs: `~/Library/Logs/OpenPresenter`
/// on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on
/// Windows, `$XDG_STATE_HOME/openpresenter/logs` (normally
/// `~/.local/state/openpresenter/logs`) elsewhere. `None` if the home folder
/// isn't known.
#[cfg(target_os = "windows")]
pub fn folder() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(local).join("OpenPresenter").join("Logs"))
}

/// The system's folder for OpenPresenter's logs: `~/Library/Logs/OpenPresenter`
/// on macOS (Console.app lists it), `%LOCALAPPDATA%\OpenPresenter\Logs` on
/// Windows, `$XDG_STATE_HOME/openpresenter/logs` (normally
/// `~/.local/state/openpresenter/logs`) elsewhere. `None` if the home folder
/// isn't known.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn folder() -> Option<PathBuf> {
    // XDG Base Directory spec: XDG_STATE_HOME if set and absolute, else
    // ~/.local/state.
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
            Some(PathBuf::from(home).join(".local/state"))
        })?;
    Some(base.join("openpresenter").join("logs"))
}

/// The local time as used in file names: `2026-11-27_19-05-03`.
pub(crate) fn time_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string()
}

/// The names in `folder` ending in `suffix`, oldest first.
pub(crate) fn names_ending(folder: &Path, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(suffix))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// The newest file ending in `suffix`.
pub(crate) fn newest(folder: &Path, suffix: &str) -> Option<PathBuf> {
    names_ending(folder, suffix)
        .pop()
        .map(|name| folder.join(name))
}
