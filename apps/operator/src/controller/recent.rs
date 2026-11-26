//! Recent files (ADR-0051): File → Open Recent lists the last 10 playlists
//! opened or saved, newest first, by name; and the playlist open when
//! OpenPresenter quit opens again when it starts, if it can be found.
//!
//! Both are kept in `settings`: the list as one path per line, the last
//! file as a path (empty when the playlist open at quit had no file).

use super::{Controller, show_error};
use slint::{ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Settings key: the recent files, one path per line, newest first.
const RECENT_SETTING: &str = "recent.files";

/// Settings key: the file open when OpenPresenter last quit.
const LAST_FILE_SETTING: &str = "recent.last";

/// How many files File → Open Recent lists.
const MAX_RECENT: usize = 10;

impl Controller {
    /// The recent files, newest first.
    fn recent_files(&self) -> Vec<PathBuf> {
        self.database()
            .and_then(|database| database.setting(RECENT_SETTING).ok().flatten())
            .map(|list| parse_recent(&list))
            .unwrap_or_default()
    }

    /// Puts `path` first in the recent files (it was opened or saved).
    pub(super) fn remember_recent(&mut self, path: &Path) {
        let list = with_first(self.recent_files(), path);
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(RECENT_SETTING, &join_recent(&list))
        {
            tracing::warn!(%error, "couldn't save the recent files");
        }
        self.show_recent_files();
    }

    /// Fills File → Open Recent with the recent files' names.
    pub(super) fn show_recent_files(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let names: Vec<SharedString> = self
            .recent_files()
            .iter()
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string())
                    .into()
            })
            .collect();
        ui.set_recent_files(ModelRc::from(Rc::new(VecModel::from(names))));
    }

    /// File → Open Recent → a file. One that can't be found (moved, or on
    /// a drive that isn't connected) says so and stays listed.
    pub fn open_recent(&mut self, index: i32) {
        let Some(path) = usize::try_from(index)
            .ok()
            .and_then(|index| self.recent_files().into_iter().nth(index))
        else {
            return;
        };
        if !path.is_file() {
            show_error(
                "File not found",
                &format!(
                    "{} can't be found. It may have been moved or deleted, or be on a drive \
                     that isn't connected.",
                    path.display()
                ),
            );
            return;
        }
        if !self.confirm_discard() {
            return;
        }
        self.open_path(&path);
    }

    /// Quitting: remembers the open playlist's file (none if it has none),
    /// to open it next time.
    pub(super) fn remember_last_file(&self) {
        let last = self
            .file
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(LAST_FILE_SETTING, &last)
        {
            tracing::warn!(%error, "couldn't remember the open file");
        }
    }

    /// Starting: opens the file that was open when OpenPresenter quit, if
    /// it is there. Returns false if there was none (or it can't be found:
    /// then OpenPresenter starts as usual).
    pub(super) fn reopen_last_file(&mut self) -> bool {
        let Some(path) = self
            .database()
            .and_then(|database| database.setting(LAST_FILE_SETTING).ok().flatten())
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
        else {
            return false;
        };
        if !path.is_file() {
            tracing::info!(file = %path.display(), "the last file isn't there: starting empty");
            return false;
        }
        self.open_path(&path);
        true
    }
}

/// The recent files from their setting: one path per line.
fn parse_recent(list: &str) -> Vec<PathBuf> {
    list.lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .take(MAX_RECENT)
        .collect()
}

/// The recent files as their setting.
fn join_recent(list: &[PathBuf]) -> String {
    list.iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `list` with `path` first (moved there if it was in it), at most
/// [`MAX_RECENT`] long.
fn with_first(mut list: Vec<PathBuf>, path: &Path) -> Vec<PathBuf> {
    list.retain(|known| known != path);
    list.insert(0, path.to_path_buf());
    list.truncate(MAX_RECENT);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_comes_first_once_and_ten_are_kept() {
        let mut list = Vec::new();
        for number in 0..12 {
            list = with_first(list, Path::new(&format!("/p/{number}.opp")));
        }
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!(list[0], Path::new("/p/11.opp"));
        let list = with_first(list, Path::new("/p/5.opp"));
        assert_eq!(list[0], Path::new("/p/5.opp"));
        assert_eq!(
            list.iter()
                .filter(|path| *path == Path::new("/p/5.opp"))
                .count(),
            1
        );
        assert_eq!(parse_recent(&join_recent(&list)), list, "round trip");
        assert!(parse_recent("").is_empty());
    }
}
