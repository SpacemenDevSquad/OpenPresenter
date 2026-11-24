//! Files dropped on the window (ADR-0016): each kind is handled as its menu
//! item would.
//!
//! - ProPresenter songs (`.pro`) and folders (a ProPresenter library): added
//!   to the library, all in one import.
//! - Text files (`.txt`) and OpenPresenter decks (`.opd`): added to the
//!   library.
//! - A ProPresenter playlist (`.proplaylist`) or an OpenPresenter
//!   presentation (`.opp`): opened in place of the open playlist, after
//!   offering to save it. Only one can be opened; if several are dropped,
//!   the first is.
//! - Anything else is listed as not imported.

use super::{Controller, show_error};
use std::path::{Path, PathBuf};

/// What a dropped file is.
#[derive(Debug, PartialEq, Eq)]
enum Dropped {
    Song,
    Folder,
    Text,
    Deck,
    ProPresenterPlaylist,
    Presentation,
    Other,
}

fn kind_of(path: &Path) -> Dropped {
    let extension = |wanted: &str| {
        path.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
    };
    if path.is_dir() {
        Dropped::Folder
    } else if import_propresenter::is_song_file(path) {
        Dropped::Song
    } else if import_propresenter::is_playlist_file(path) {
        Dropped::ProPresenterPlaylist
    } else if extension(presentation_file::EXTENSION) {
        Dropped::Presentation
    } else if extension("txt") {
        Dropped::Text
    } else if extension(presentation_file::DECK_EXTENSION) {
        Dropped::Deck
    } else {
        Dropped::Other
    }
}

impl Controller {
    /// Files and folders were dropped on the window.
    pub fn files_dropped(&mut self, paths: Vec<PathBuf>) {
        let mut songs = Vec::new();
        let mut texts = Vec::new();
        let mut decks = Vec::new();
        let mut to_open: Vec<(PathBuf, Dropped)> = Vec::new();
        let mut others = Vec::new();
        for path in paths {
            match kind_of(&path) {
                Dropped::Song => songs.push(path),
                Dropped::Folder => songs.extend(import_propresenter::find_songs(&path)),
                Dropped::Text => texts.push(path),
                Dropped::Deck => decks.push(path),
                kind @ (Dropped::ProPresenterPlaylist | Dropped::Presentation) => {
                    to_open.push((path, kind));
                }
                Dropped::Other => others.push(path),
            }
        }

        if let Some((path, kind)) = to_open.first()
            && self.confirm_discard()
        {
            match kind {
                Dropped::ProPresenterPlaylist => self.open_propresenter_playlist(path),
                _ => self.open_path(path),
            }
        }
        if to_open.len() > 1 {
            others.extend(to_open.into_iter().skip(1).map(|(path, _)| path));
        }
        if !songs.is_empty() {
            self.import_propresenter_songs(songs);
        }
        if !texts.is_empty() {
            self.import_text_files(texts);
        }
        if !decks.is_empty() {
            self.import_deck_files(decks);
        }
        if !others.is_empty() {
            let names: Vec<String> = others
                .iter()
                .map(|path| {
                    path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    )
                })
                .collect();
            show_error(
                "Not imported",
                &format!(
                    "OpenPresenter can't import {}. Drop ProPresenter songs (.pro) or library folders, \
                     a ProPresenter playlist (.proplaylist), a presentation (.opp), OpenPresenter decks (.opd) or text files (.txt). \
                     Only one playlist or presentation can be opened at a time.",
                    names.join(", ")
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_files_are_told_apart_by_extension() {
        assert_eq!(kind_of(Path::new("Amazing Grace.pro")), Dropped::Song);
        assert_eq!(kind_of(Path::new("SONG.PRO")), Dropped::Song);
        assert_eq!(
            kind_of(Path::new("Sunday.proplaylist")),
            Dropped::ProPresenterPlaylist
        );
        assert_eq!(kind_of(Path::new("Sunday.opp")), Dropped::Presentation);
        assert_eq!(kind_of(Path::new("lyrics.txt")), Dropped::Text);
        assert_eq!(kind_of(Path::new("Amazing Grace.opd")), Dropped::Deck);
        assert_eq!(kind_of(Path::new("photo.jpg")), Dropped::Other);
        assert_eq!(kind_of(&std::env::temp_dir()), Dropped::Folder);
    }
}
