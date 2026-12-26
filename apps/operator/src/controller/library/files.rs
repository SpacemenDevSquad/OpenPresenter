//! Importing and exporting presentations and whole libraries.

use crate::controller::Controller;
use crate::controller::library::adding::AddQueue;
use crate::controller::library::dialogs::Pending;
use crate::controller::window::show_error;
use database::DeckId;
use std::path::Path;

impl Controller {
    /// Right-click → Export…: saves the deck as a `.opd` file (ADR-0004),
    /// named after it.
    pub fn export_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        let Some(mut path) = dialogs::FileDialog::new()
            .set_title("Export deck")
            .add_filter("OpenPresenter deck", &[presentation_file::DECK_EXTENSION])
            .set_file_name(format!(
                "{}.{}",
                file_name_safe(&deck.title, "Deck"),
                presentation_file::DECK_EXTENSION
            ))
            .save_file()
        else {
            return;
        };
        if path
            .extension()
            .is_none_or(|extension| extension != presentation_file::DECK_EXTENSION)
        {
            path.set_extension(presentation_file::DECK_EXTENSION);
        }
        let images = self.images_of(&deck.slides);
        // Its sounds go in too, like its pictures (ADR-0012), and its fonts
        // that aren't bundled (ADR-0002).
        let sounds = self.packed_sounds(&deck.slides);
        let fonts = self.fonts_of(&model::font_families_used(&deck.slides));
        let attachments = presentation_file::Attachments {
            images,
            sounds,
            fonts,
        };
        match presentation_file::save_deck(&path, &deck, &attachments) {
            Ok(()) => {
                tracing::info!(file = %path.display(), title = %deck.title, "exported a deck")
            }
            Err(error) => show_error("Couldn't export the deck", &error.to_string()),
        }
    }

    /// File → Import to Library → OpenPresenter Deck…: adds `.opd` files to
    /// the library, after choosing a category.
    pub fn file_import_deck(&mut self) {
        let Some(paths) = dialogs::FileDialog::new()
            .set_title("Import OpenPresenter decks")
            .add_filter("OpenPresenter deck", &[presentation_file::DECK_EXTENSION])
            .pick_files()
        else {
            return;
        };
        self.import_deck_files(paths);
    }

    /// Adds `.opd` files to the library, after choosing a category (Overwrite
    /// / Keep both / Skip for titles that exist).
    pub(crate) fn import_deck_files(&mut self, paths: Vec<std::path::PathBuf>) {
        let mut decks = Vec::new();
        for path in paths {
            match presentation_file::load_deck(&path) {
                Ok((deck, attachments)) => {
                    // Sounds a skipped deck brought are removed once adding
                    // ends (ADR-0012); pictures and fonts stay until purged.
                    self.store_images(&attachments.images);
                    self.store_sounds(attachments.sounds);
                    self.store_fonts(&attachments.fonts);
                    decks.push(deck);
                }
                Err(error) => show_error(
                    "Couldn't import the deck",
                    &format!("{}: {error}", path.display()),
                ),
            }
        }
        self.ask_category_and_add(decks);
    }

    /// "Export Library…".
    pub fn export_library(&mut self) {
        let Some(database) = self.database() else {
            return;
        };
        let library = match database.export_library() {
            Ok(library) => library,
            Err(error) => {
                show_error("Couldn't read the library", &error.to_string());
                return;
            }
        };
        let Some(mut path) = dialogs::FileDialog::new()
            .set_title("Export Library")
            .add_filter(
                "OpenPresenter library",
                &[presentation_file::LIBRARY_EXTENSION],
            )
            .set_file_name(format!("Library.{}", presentation_file::LIBRARY_EXTENSION))
            .save_file()
        else {
            return;
        };
        if path
            .extension()
            .is_none_or(|extension| extension != presentation_file::LIBRARY_EXTENSION)
        {
            path.set_extension(presentation_file::LIBRARY_EXTENSION);
        }
        let images = self.images_of(library.decks.iter().flat_map(|deck| &deck.slides));
        // The videos its decks use go in too (ADR-0004). Copying them in
        // can take a while: it happens in the background.
        let videos = self.library_videos(library.decks.iter().flat_map(|deck| &deck.slides));
        // Sounds go inside, like pictures (ADR-0012); read on the thread.
        let sound_files = self.sound_files(library.decks.iter().flat_map(|deck| &deck.slides));
        // And their fonts (ADR-0002), found on the thread.
        let families =
            model::font_families_used(library.decks.iter().flat_map(|deck| &deck.slides));
        let spawned = std::thread::Builder::new()
            .name("export-library".into())
            .spawn(move || {
                let sounds = crate::controller::media::sounds::read_sounds(sound_files);
                let (fonts, left_out) = crate::controller::media::fonts::fonts_to_carry(&families);
                let attachments = presentation_file::Attachments {
                    images,
                    sounds,
                    fonts,
                };
                let result =
                    presentation_file::save_library(&path, &library, &attachments, &videos);
                let decks = library.decks.len();
                let _ = slint::invoke_from_event_loop(move || match result {
                    Ok(()) => {
                        tracing::info!(
                            file = %path.display(),
                            decks,
                            videos = videos.len(),
                            "exported the library"
                        );
                        crate::controller::with_controller(|controller| {
                            controller.say_fonts_left_out(left_out);
                        });
                    }
                    Err(error) => show_error("Couldn't export the library", &error.to_string()),
                });
            });
        if let Err(error) = spawned {
            show_error("Couldn't export the library", &error.to_string());
        }
    }

    /// "Import Library…": adds every deck of a `.oplib` file, asking about
    /// same titles.
    pub fn import_library(&mut self) {
        if self.database().is_none() {
            return;
        }
        let Some(path) = dialogs::FileDialog::new()
            .set_title("Import Library")
            .add_filter(
                "OpenPresenter library",
                &[presentation_file::LIBRARY_EXTENSION],
            )
            .pick_file()
        else {
            return;
        };
        self.import_library_file(&path);
    }

    /// Adds every deck of the `.oplib` file at `path`, asking about same
    /// titles: from "Import Library…", a drop, or a file opened from the
    /// system (ADR-0019).
    pub fn import_library_file(&mut self, path: &Path) {
        if self.database().is_none() {
            return;
        }
        let mut file = match presentation_file::load_library(path) {
            Ok(file) => file,
            Err(error) => {
                show_error("Couldn't import the library", &error.to_string());
                return;
            }
        };
        self.store_images(&file.attachments.images);
        self.store_sounds(std::mem::take(&mut file.attachments.sounds));
        self.store_fonts(&std::mem::take(&mut file.attachments.fonts));
        let library = std::mem::take(&mut file.data);
        // Its videos are copied into the videos' folder in the background
        // (ADR-0004); slides using one show it once it is there.
        self.unpack_videos(file);
        if let Some(database) = self.database() {
            for name in &library.categories {
                if let Err(error) = database.category_named(name) {
                    tracing::warn!(%error, category = %name, "skipped a category");
                }
            }
        }
        tracing::info!(file = %path.display(), decks = library.decks.len(), "importing a library");
        // A second library while the first is still being added joins it.
        if let Some(adding) = self.adding.as_mut() {
            adding.decks.extend(library.decks);
        } else {
            self.adding = Some(AddQueue {
                decks: library.decks.into(),
                current: None,
                for_all: None,
                added: 0,
            });
            self.continue_adding();
        }
        self.refresh_library();
    }

    /// "Clear Library…".
    pub fn clear_library(&mut self) {
        let count = self
            .database()
            .and_then(|database| database.deck_count().ok())
            .unwrap_or(0);
        self.open_confirm_dialog(
            "Clear the whole library?",
            &format!(
                "All {count} decks are deleted from the library. This can't be undone; export \
                 the library first if you might want it back. Categories and presentations \
                 are kept."
            ),
            "Clear Library",
            Pending::ClearLibrary,
        );
    }
}

/// `title` as a file name: characters that file systems refuse become
/// dashes. `fallback` if nothing is left.
pub(crate) fn file_name_safe(title: &str, fallback: &str) -> String {
    let name: String = title
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    if name.is_empty() {
        fallback.to_string()
    } else {
        name
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/library/files.rs"]
mod tests;
