//! Files dropped on the window (ADR-0006): each kind is handled as its menu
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
//! - Pictures: added to the slide being edited, in the Edit tab
//!   (ADR-0009).
//! - Anything else: "Unsupported file type".

use super::{Controller, show_error};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};

/// The Show tab's number in the window's tab bar.
const SHOW_TAB: i32 = 0;
/// The Edit tab's number in the window's tab bar.
const EDIT_TAB: i32 = 1;
/// The Overlays tab (it edits props and themes with the same editor).
const OVERLAYS_TAB: i32 = 2;

/// What a dropped file is.
#[derive(Debug, PartialEq, Eq)]
enum Dropped {
    Song,
    Folder,
    Text,
    Deck,
    /// A library file, imported into the library (ADR-0019).
    Library,
    Picture,
    PowerPoint,
    Video,
    /// A sound (ADR-0012).
    Audio,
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
    } else if extension(presentation_file::EXTENSION)
        || extension(presentation_file::BUNDLE_EXTENSION)
    {
        // A bundle opens like a presentation, as a new playlist (ADR-0004).
        Dropped::Presentation
    } else if extension("txt") {
        Dropped::Text
    } else if extension(presentation_file::DECK_EXTENSION) {
        Dropped::Deck
    } else if extension(presentation_file::LIBRARY_EXTENSION) {
        Dropped::Library
    } else if media::EXTENSIONS.iter().any(|picture| extension(picture)) {
        Dropped::Picture
    } else if import_pptx::EXTENSIONS.iter().any(|kind| extension(kind)) {
        Dropped::PowerPoint
    } else if media::VIDEO_EXTENSIONS.iter().any(|kind| extension(kind)) {
        Dropped::Video
    } else if media::AUDIO_EXTENSIONS.iter().any(|kind| extension(kind)) {
        Dropped::Audio
    } else {
        Dropped::Other
    }
}

impl Controller {
    /// The Show grid's slide files were dropped on, if the Show tab is open:
    /// the slide under the mouse, found by moving Slint's pointer there (a
    /// slide card reports it). Where the mouse position is unknown (Linux),
    /// the selected slide.
    fn show_slide_dropped_on(&self, position: Option<slint::LogicalPosition>) -> Option<usize> {
        let ui = self.ui.upgrade()?;
        if ui.get_current_tab() != SHOW_TAB {
            return None;
        }
        let Some(position) = position else {
            return self.slide_selection.first().copied();
        };
        ui.set_pointed_slide(-1);
        ui.window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
        usize::try_from(ui.get_pointed_slide()).ok()
    }

    /// Files and folders were dropped on the window; `position` is where
    /// the mouse was, in the window, if the system tells (ADR-0006).
    pub fn files_dropped(&mut self, paths: Vec<PathBuf>, position: Option<slint::LogicalPosition>) {
        let mut songs = Vec::new();
        let mut texts = Vec::new();
        let mut decks = Vec::new();
        let mut pictures = Vec::new();
        let mut powerpoints = Vec::new();
        let mut videos = Vec::new();
        let mut sounds = Vec::new();
        let mut to_open: Vec<(PathBuf, Dropped)> = Vec::new();
        let mut others = Vec::new();
        let mut libraries = Vec::new();
        for path in paths {
            match kind_of(&path) {
                Dropped::Song => songs.push(path),
                Dropped::Folder => songs.extend(import_propresenter::find_songs(&path)),
                Dropped::Text => texts.push(path),
                Dropped::Deck => decks.push(path),
                Dropped::Library => libraries.push(path),
                Dropped::Picture => pictures.push(path),
                Dropped::PowerPoint => powerpoints.push(path),
                Dropped::Video => videos.push(path),
                Dropped::Audio => sounds.push(path),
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
        if !powerpoints.is_empty() {
            self.import_powerpoint_files(powerpoints);
        }
        if !decks.is_empty() {
            self.import_deck_files(decks);
        }
        for library in libraries {
            self.import_library_file(&library);
        }
        // On the Show tab, pictures, videos and sounds go into the slide
        // they were dropped on (ADR-0006).
        if !(pictures.is_empty() && videos.is_empty() && sounds.is_empty())
            && let Some(index) = self.show_slide_dropped_on(position)
        {
            self.drop_into_show_slide(
                index,
                std::mem::take(&mut pictures),
                std::mem::take(&mut videos),
                std::mem::take(&mut sounds),
            );
        }
        if !pictures.is_empty() {
            let editing = self
                .ui
                .upgrade()
                .is_some_and(|ui| matches!(ui.get_current_tab(), EDIT_TAB | OVERLAYS_TAB));
            if editing && self.editor_current_slide().is_some() {
                self.editor_add_pictures(pictures);
            } else {
                show_error(
                    "Pictures go on slides",
                    "Drop them on a slide in the Edit tab, or on a prop or theme in the Overlays tab.",
                );
            }
        }
        if !videos.is_empty() {
            let editing = self
                .ui
                .upgrade()
                .is_some_and(|ui| matches!(ui.get_current_tab(), EDIT_TAB | OVERLAYS_TAB));
            if editing && self.editor_current_slide().is_some() {
                self.editor_add_videos(videos);
            } else {
                show_error(
                    "Videos go on slides",
                    "Drop them on a slide in the Edit tab, or on a prop or screen in the Overlays tab.",
                );
            }
        }
        if !sounds.is_empty() {
            let editing = self
                .ui
                .upgrade()
                .is_some_and(|ui| matches!(ui.get_current_tab(), EDIT_TAB | OVERLAYS_TAB));
            if editing && self.editor_current_slide().is_some() {
                self.editor_add_sounds(sounds);
            } else {
                show_error(
                    "Sounds go on slides",
                    "Drop them on a slide in the Edit tab, or on a prop or screen in the Overlays tab.",
                );
            }
        }
        if !others.is_empty() {
            // The owner asked for a short message.
            show_error("Unsupported file type", "");
        }
    }

    /// Files opened from the system (double-clicked, the Dock, Open With,
    /// or named when starting OpenPresenter, ADR-0019): handled as if
    /// dropped on the window. A playlist opened before the output engine
    /// has connected opens once it has, instead of the last playlist.
    pub fn open_files(&mut self, mut paths: Vec<PathBuf>) {
        if !self.connected_before
            && let Some(first) = paths
                .iter()
                .position(|path| kind_of(path) == Dropped::Presentation)
        {
            self.file_to_open = Some(paths.remove(first));
        }
        if !paths.is_empty() {
            tracing::info!(files = paths.len(), "opening files from the system");
            self.files_dropped(paths, None);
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
        assert_eq!(kind_of(Path::new("Sunday.opb")), Dropped::Presentation);
        assert_eq!(kind_of(Path::new("Walk-in.mp3")), Dropped::Audio);
        assert_eq!(kind_of(Path::new("Intro.MOV")), Dropped::Video);
        assert_eq!(kind_of(Path::new("lyrics.txt")), Dropped::Text);
        assert_eq!(kind_of(Path::new("Amazing Grace.opd")), Dropped::Deck);
        assert_eq!(kind_of(Path::new("Church.OPLIB")), Dropped::Library);
        assert_eq!(kind_of(Path::new("photo.jpg")), Dropped::Picture);
        assert_eq!(kind_of(Path::new("logo.SVG")), Dropped::Picture);
        assert_eq!(kind_of(Path::new("notes.docx")), Dropped::Other);
        assert_eq!(kind_of(&std::env::temp_dir()), Dropped::Folder);
    }
}
