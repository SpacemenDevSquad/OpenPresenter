//! ProPresenter 7 import (ADR-0007): songs into the library, and a
//! playlist as a new playlist.
//!
//! - File → Import to Library → ProPresenter Library Folder… imports every
//!   `.pro` file in a folder (and its subfolders); … ProPresenter Songs…
//!   imports chosen `.pro` files. Both then ask for a category, like a text
//!   import, with Overwrite / Keep both / Skip for titles that exist.
//! - File → Import Playlist → ProPresenter Playlist… opens a `.proplaylist`
//!   in place of the open playlist (after offering to save it), as a new,
//!   unsaved playlist named after the ProPresenter one.
//!
//! Songs are read on another thread, so a large library doesn't freeze the
//! window. What couldn't be imported is listed afterwards.

use crate::controller::Controller;
use crate::controller::window::show_error;
use model::{Item, LibraryDeck};
use std::path::{Path, PathBuf};

/// At most this many problems are listed; the rest are counted.
const MAX_LISTED_PROBLEMS: usize = 12;

impl Controller {
    /// File → Import to Library → ProPresenter Library Folder….
    pub fn file_import_propresenter_folder(&mut self) {
        let Some(folder) = dialogs::FileDialog::new()
            .set_title("Import a ProPresenter library folder")
            .pick_folder()
        else {
            return;
        };
        self.import_propresenter_folder(&folder);
    }

    /// File → Import to Library → ProPresenter Songs….
    pub fn file_import_propresenter_songs(&mut self) {
        let Some(paths) = dialogs::FileDialog::new()
            .set_title("Import ProPresenter songs")
            .add_filter("ProPresenter song", &["pro"])
            .pick_files()
        else {
            return;
        };
        self.import_propresenter_songs(paths);
    }

    /// Imports every song in `folder` (and its subfolders) to the library.
    pub(crate) fn import_propresenter_folder(&mut self, folder: &Path) {
        let songs = import_propresenter::find_songs(folder);
        if songs.is_empty() {
            show_error(
                "No ProPresenter songs",
                &format!("There are no .pro files in {}.", folder.display()),
            );
            return;
        }
        self.import_propresenter_songs(songs);
    }

    /// Reads `paths` (`.pro` files) on another thread, then asks for a
    /// category and adds them to the library.
    pub(crate) fn import_propresenter_songs(&mut self, paths: Vec<PathBuf>) {
        let ui = self.ui.clone();
        tracing::info!(count = paths.len(), "importing ProPresenter songs");
        std::thread::spawn(move || {
            let mut decks = Vec::new();
            let mut problems = Vec::new();
            // Read as one import, so songs can share their groups' colors.
            for (_, song) in import_propresenter::read_song_files(&paths) {
                match song {
                    Ok(song) if song.item.slides.is_empty() => {
                        problems.push(format!(
                            "“{}” has no slides; it was left out.",
                            song.item.title
                        ));
                    }
                    Ok(song) => {
                        decks.push(song.item);
                        problems.extend(song.problems);
                    }
                    Err(error) => problems.push(format!("{error}; it was left out.")),
                }
            }
            let _ = ui.upgrade_in_event_loop(move |_| {
                crate::controller::with_controller(|controller| {
                    controller.propresenter_songs_read(decks, problems)
                });
            });
        });
    }

    /// The songs were read: lists what was left out, then asks for a
    /// category and adds them.
    fn propresenter_songs_read(&mut self, items: Vec<Item>, problems: Vec<String>) {
        report_problems("Some things weren't imported", &problems);
        let transition = self.deck_defaults().transition;
        let decks = items
            .iter()
            .filter_map(LibraryDeck::from_item)
            .map(|mut deck| {
                // New decks start with the transition from Settings → Deck.
                deck.transition = transition;
                deck
            })
            .collect();
        self.ask_category_and_add(decks);
    }

    /// File → Import Playlist → ProPresenter Playlist….
    pub fn file_import_propresenter_playlist(&mut self) {
        self.confirm_discard(|controller, go_on| {
            if go_on {
                controller.choose_propresenter_playlist();
            }
        });
    }

    fn choose_propresenter_playlist(&mut self) {
        let Some(path) = dialogs::FileDialog::new()
            .set_title("Import a ProPresenter playlist")
            .add_filter("ProPresenter playlist", &["proplaylist"])
            .pick_file()
        else {
            return;
        };
        self.open_propresenter_playlist(&path);
    }

    /// Opens a ProPresenter playlist in place of the open playlist. The
    /// caller has already offered to save unsaved changes.
    pub(crate) fn open_propresenter_playlist(&mut self, path: &Path) {
        let defaults = self.deck_defaults();
        let mut playlist = match import_propresenter::read_playlist_file(path) {
            Ok(playlist) => playlist,
            Err(error) => {
                show_error("Couldn't import the playlist", &error.to_string());
                return;
            }
        };
        for item in &mut playlist.presentation.items {
            if !item.is_divider() {
                item.transition = defaults.transition;
            }
        }
        tracing::info!(file = %path.display(), name = %playlist.name, "imported a ProPresenter playlist");
        self.viewing = None;
        self.file = None;
        self.replace_presentation(playlist.presentation);
        // Not saved anywhere yet; it is named after the ProPresenter one.
        self.import_name = Some(playlist.name);
        self.unsaved = true;
        self.send_presentation(false);
        self.show_title();
        self.presentation_changed();
        report_problems("Some things weren't imported", &playlist.problems);
    }
}

/// Lists `problems` (if any) in one message.
fn report_problems(title: &str, problems: &[String]) {
    if problems.is_empty() {
        return;
    }
    for problem in problems {
        tracing::warn!(%problem, "import");
    }
    let mut message: Vec<String> = problems
        .iter()
        .take(MAX_LISTED_PROBLEMS)
        .map(|problem| format!("• {problem}"))
        .collect();
    if problems.len() > MAX_LISTED_PROBLEMS {
        message.push(format!(
            "…and {} more.",
            problems.len() - MAX_LISTED_PROBLEMS
        ));
    }
    crate::messages::tell(crate::messages::Level::Warning, title, &message.join("\n"));
}
