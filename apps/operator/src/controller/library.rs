//! The library (ADR-0008): the sidebar on the Show tab, adding songs (with
//! the category and same-title prompts), and Settings → Library.
//!
//! Dialogs are part of the window, so they don't block: opening one stores
//! what it is for in [`Pending`], and its answer comes back through one of
//! the `*_answer` methods.

use super::{Controller, show_error};
use crate::{CategoryRow, LibraryRow};
use database::{Added, CategoryFilter, CategoryId, Database, OnSameTitle, SongId};
use model::{LibrarySong, SlideSize};
use slint::{ModelRc, VecModel};
use std::collections::VecDeque;

/// Setting: whether the library sidebar is open ("true"/"false").
const SIDEBAR_OPEN_SETTING: &str = "library.sidebar_open";

/// Setting: the category last chosen when adding songs ("" for none).
const LAST_CATEGORY_SETTING: &str = "library.last_category";

/// What an open library dialog is for.
pub(super) enum Pending {
    /// Choosing a category for songs about to be added.
    CategoryForAdd(Vec<LibrarySong>),
    /// Choosing a new category for one song.
    CategoryForMove(SongId),
    /// A same-title question about the queue's current song.
    SameTitle,
    /// "Are you sure?" before deleting a song.
    DeleteSong(SongId),
    /// "Are you sure?" before clearing the library.
    ClearLibrary,
    /// "Are you sure?" before deleting a category.
    DeleteCategory(CategoryId),
    /// Typing a new name for a category.
    RenameCategory(CategoryId),
    /// Typing a new title for a library song.
    RenameSong(SongId),
    /// Typing a new title for a presentation item.
    RenameItem(usize),
    /// "Are you sure?" before removing an item from the presentation.
    RemoveItem(usize),
}

/// Songs being added to the library one by one, pausing to ask when a
/// title already exists.
pub(super) struct AddQueue {
    songs: VecDeque<LibrarySong>,
    /// The song waiting for a same-title answer.
    current: Option<LibrarySong>,
    /// An answer given "for all the others".
    for_all: Option<OnSameTitle>,
    added: u32,
}

impl Controller {
    pub(super) fn database(&self) -> Option<&Database> {
        self.database.as_ref().ok()
    }

    /// Reads the saved sidebar state and fills the library. Called once the
    /// window exists.
    pub fn start_library(&mut self) {
        if let Some(database) = self.database() {
            self.library_open = database
                .setting(SIDEBAR_OPEN_SETTING)
                .ok()
                .flatten()
                .is_none_or(|value| value == "true");
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.set_library_open(self.library_open);
        }
        self.refresh_library();
    }

    // ---------------------------------------------------------------------
    // The sidebar
    // ---------------------------------------------------------------------

    /// Opens or closes the sidebar, and remembers it.
    pub fn toggle_library(&mut self) {
        self.library_open = !self.library_open;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_library_open(self.library_open);
        }
        if let Some(database) = self.database()
            && let Err(error) =
                database.set_setting(SIDEBAR_OPEN_SETTING, &self.library_open.to_string())
        {
            tracing::warn!(%error, "could not save the sidebar setting");
        }
    }

    /// The search box changed.
    pub fn library_searched(&mut self, query: &str) {
        self.library_query = query.to_string();
        self.refresh_songs();
    }

    /// The category filter changed: 0 is all songs, then each category in
    /// order.
    pub fn library_filter_changed(&mut self, index: usize) {
        self.library_filter = match index {
            0 => CategoryFilter::All,
            other => self
                .categories
                .get(other - 1)
                .map_or(CategoryFilter::All, |category| {
                    CategoryFilter::Category(category.id)
                }),
        };
        self.refresh_songs();
    }

    /// Right-click → Add to Presentation: adds the song to the end of the
    /// presentation. The live slide stays up.
    pub fn add_library_song(&mut self, id: SongId) {
        let Some(song) = self.read_song(id) else {
            return;
        };
        self.append_to_presentation(song);
    }

    /// "+ Add to presentation" on an opened library song.
    pub fn add_viewed_song(&mut self) {
        if let Some((_, song)) = self.viewing.clone() {
            self.append_to_presentation(song);
        }
    }

    fn append_to_presentation(&mut self, song: LibrarySong) {
        tracing::info!(title = %song.title, "added a library song to the presentation");
        self.presentation
            .items
            .push(song.to_item(self.presentation.slide_size));
        self.mark_presentation_edited();
        self.send_presentation(true);
        self.presentation_changed();
    }

    /// A click on a song: shows it in the grid (not live) and in the
    /// editor.
    pub fn open_library_song(&mut self, id: SongId) {
        let Some(song) = self.read_song(id) else {
            return;
        };
        self.song_history.reset(song.clone());
        self.viewing = Some((id, song));
        self.show_grid();
    }

    /// "Back to presentation".
    pub fn close_song_view(&mut self) {
        self.viewing = None;
        self.show_grid();
    }

    /// Right-click → Rename…: asks for the song's new title.
    pub fn rename_library_song(&mut self, id: SongId) {
        let Some(song) = self.read_song(id) else {
            return;
        };
        self.dialog = Some(Pending::RenameSong(id));
        if let Some(ui) = self.ui.upgrade() {
            ui.set_name_dialog_title(format!("Rename “{}”", song.title).into());
            ui.set_name_dialog_value(song.title.into());
            ui.set_name_dialog_open(true);
        }
    }

    fn apply_song_rename(&mut self, id: SongId, title: &str) {
        let Some(database) = self.database() else {
            return;
        };
        if let Err(error) = database.rename_song(id, title) {
            show_error("Couldn't rename the song", &error.to_string());
            return;
        }
        if let Some((viewed, song)) = &mut self.viewing
            && *viewed == id
        {
            title.trim().clone_into(&mut song.title);
            self.show_grid();
        }
        self.refresh_songs();
    }

    /// Right-click → Change category….
    pub fn change_song_category(&mut self, id: SongId) {
        let Some(song) = self.read_song(id) else {
            return;
        };
        let current = song.category.clone().unwrap_or_default();
        self.open_category_dialog(
            "Change category",
            &format!("Choose a category for “{}”, or none.", song.title),
            "Move",
            &current,
            Pending::CategoryForMove(id),
        );
    }

    /// Right-click → Delete….
    pub fn delete_library_song(&mut self, id: SongId) {
        let Some(song) = self.read_song(id) else {
            return;
        };
        self.open_confirm_dialog(
            &format!("Delete “{}”?", song.title),
            "It is removed from the library. Presentations that already contain it keep their copy.",
            "Delete",
            Pending::DeleteSong(id),
        );
    }

    fn read_song(&self, id: SongId) -> Option<LibrarySong> {
        match self.database()?.song(id) {
            Ok(Some(song)) => Some(song),
            Ok(None) => None,
            Err(error) => {
                show_error("Couldn't read the song", &error.to_string());
                None
            }
        }
    }

    // ---------------------------------------------------------------------
    // Adding songs
    // ---------------------------------------------------------------------

    /// File → Import Text to Library…: each text file becomes a library
    /// song (16:9, the default slide size), after choosing a category.
    pub fn file_import_text(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Import text files to the library")
            .add_filter("Text", &["txt"])
            .pick_files()
        else {
            return;
        };
        let mut songs = Vec::new();
        for path in paths {
            match presentation_file::import_text(&path, SlideSize::default()) {
                Ok(item) if item.slides.is_empty() => show_error(
                    "Nothing to import",
                    &format!("{} has no slides (it is empty).", path.display()),
                ),
                Ok(item) => songs.push(LibrarySong {
                    title: item.title,
                    category: None,
                    slide_size: SlideSize::default(),
                    slides: item.slides,
                }),
                Err(error) => show_error("Couldn't import the file", &error.to_string()),
            }
        }
        self.ask_category_and_add(songs);
    }

    /// ⋯ → Add to Library… next to an item's title: adds it to the library.
    pub fn add_item_to_library(&mut self, item_index: usize) {
        // Dividers aren't songs; their menu doesn't offer this.
        let Some(item) = self
            .presentation
            .items
            .get(item_index)
            .filter(|item| !item.is_divider())
        else {
            return;
        };
        let song = LibrarySong {
            title: item.title.clone(),
            category: None,
            slide_size: self.presentation.slide_size,
            slides: item.slides.clone(),
        };
        self.ask_category_and_add(vec![song]);
    }

    fn ask_category_and_add(&mut self, songs: Vec<LibrarySong>) {
        if songs.is_empty() || self.database().is_none() {
            if let Err(message) = &self.database {
                show_error("The library isn't available", message);
            }
            return;
        }
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_CATEGORY_SETTING).ok().flatten())
            .unwrap_or_default();
        let message = match songs.as_slice() {
            [song] => format!(
                "Add “{}” to the library in which category? Choose none to leave it without one.",
                song.title
            ),
            _ => format!(
                "Add {} songs to the library in which category? Choose none to leave them without one.",
                songs.len()
            ),
        };
        self.open_category_dialog(
            "Add to library",
            &message,
            "Add",
            &last,
            Pending::CategoryForAdd(songs),
        );
    }

    /// Adds songs to the library one by one. Stops at a song whose title
    /// already exists to ask, unless an answer "for all" was given.
    fn continue_adding(&mut self) {
        loop {
            let Some(queue) = &mut self.adding else {
                return;
            };
            let Some(song) = queue.songs.pop_front() else {
                let added = queue.added;
                self.adding = None;
                tracing::info!(added, "finished adding songs to the library");
                self.refresh_library();
                return;
            };
            let Some(database) = self.database.as_ref().ok() else {
                self.adding = None;
                return;
            };
            let exists = matches!(database.song_with_title(&song.title), Ok(Some(_)));
            let choice = match (exists, queue.for_all) {
                (false, _) => OnSameTitle::Skip,
                (true, Some(choice)) => choice,
                (true, None) => {
                    let remaining = queue
                        .songs
                        .iter()
                        .filter(|other| {
                            matches!(database.song_with_title(&other.title), Ok(Some(_)))
                        })
                        .count();
                    let title = song.title.clone();
                    queue.current = Some(song);
                    self.dialog = Some(Pending::SameTitle);
                    if let Some(ui) = self.ui.upgrade() {
                        ui.set_conflict_title(title.into());
                        ui.set_conflict_remaining(remaining as i32);
                        ui.set_conflict_for_all(false);
                        ui.set_conflict_dialog_open(true);
                    }
                    return;
                }
            };
            self.store_song(&song, choice);
        }
    }

    fn store_song(&mut self, song: &LibrarySong, choice: OnSameTitle) {
        let Some(database) = self.database.as_ref().ok() else {
            return;
        };
        match database.add_song(song, choice) {
            Ok(Added::New(_) | Added::Overwrote(_)) => {
                if let Some(queue) = &mut self.adding {
                    queue.added += 1;
                }
            }
            Ok(Added::Skipped) => {}
            Err(error) => show_error("Couldn't add the song", &error.to_string()),
        }
    }

    // ---------------------------------------------------------------------
    // Settings → Library
    // ---------------------------------------------------------------------

    /// "Export library…".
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
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export library")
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
        match presentation_file::save_library(&path, &library) {
            Ok(()) => tracing::info!(
                file = %path.display(),
                songs = library.songs.len(),
                "exported the library"
            ),
            Err(error) => show_error("Couldn't export the library", &error.to_string()),
        }
    }

    /// "Import library…": adds every song of a `.oplib` file, asking about
    /// same titles.
    pub fn import_library(&mut self) {
        if self.database().is_none() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import library")
            .add_filter(
                "OpenPresenter library",
                &[presentation_file::LIBRARY_EXTENSION],
            )
            .pick_file()
        else {
            return;
        };
        let library = match presentation_file::load_library(&path) {
            Ok(library) => library,
            Err(error) => {
                show_error("Couldn't import the library", &error.to_string());
                return;
            }
        };
        if let Some(database) = self.database() {
            for name in &library.categories {
                if let Err(error) = database.category_named(name) {
                    tracing::warn!(%error, category = %name, "skipped a category");
                }
            }
        }
        tracing::info!(file = %path.display(), songs = library.songs.len(), "importing a library");
        self.adding = Some(AddQueue {
            songs: library.songs.into(),
            current: None,
            for_all: None,
            added: 0,
        });
        self.continue_adding();
        self.refresh_library();
    }

    /// "Clear library…".
    pub fn clear_library(&mut self) {
        let count = self
            .database()
            .and_then(|database| database.song_count().ok())
            .unwrap_or(0);
        self.open_confirm_dialog(
            "Clear the whole library?",
            &format!(
                "All {count} songs are deleted from the library. This can't be undone; export \
                 the library first if you might want it back. Categories and presentations \
                 are kept."
            ),
            "Clear library",
            Pending::ClearLibrary,
        );
    }

    /// "Add category".
    pub fn create_category(&mut self, name: &str) {
        let Some(database) = self.database() else {
            return;
        };
        if name.trim().is_empty() {
            return;
        }
        if let Err(error) = database.category_named(name) {
            show_error("Couldn't add the category", &error.to_string());
        }
        self.refresh_library();
    }

    /// A category's "Rename…".
    pub fn rename_category(&mut self, id: CategoryId) {
        let Some(category) = self.categories.iter().find(|category| category.id == id) else {
            return;
        };
        let name = category.name.clone();
        self.dialog = Some(Pending::RenameCategory(id));
        if let Some(ui) = self.ui.upgrade() {
            ui.set_name_dialog_title(format!("Rename “{name}”").into());
            ui.set_name_dialog_value(name.into());
            ui.set_name_dialog_open(true);
        }
    }

    /// A category's "Delete…".
    pub fn delete_category(&mut self, id: CategoryId) {
        let Some(category) = self.categories.iter().find(|category| category.id == id) else {
            return;
        };
        let message = format!(
            "Its {} songs stay in the library, with no category.",
            category.song_count
        );
        let title = format!("Delete the category “{}”?", category.name);
        self.open_confirm_dialog(&title, &message, "Delete", Pending::DeleteCategory(id));
    }

    // ---------------------------------------------------------------------
    // Dialogs
    // ---------------------------------------------------------------------

    fn open_category_dialog(
        &mut self,
        title: &str,
        message: &str,
        ok: &str,
        preselected: &str,
        pending: Pending,
    ) {
        self.dialog = Some(pending);
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let names: Vec<slint::SharedString> = self
            .categories
            .iter()
            .map(|category| category.name.clone().into())
            .collect();
        let preselected = if self
            .categories
            .iter()
            .any(|category| category.name == preselected)
        {
            preselected
        } else {
            ""
        };
        ui.set_category_names(ModelRc::new(VecModel::from(names)));
        ui.set_category_dialog_title(title.into());
        ui.set_category_dialog_message(message.into());
        ui.set_category_dialog_ok(ok.into());
        ui.set_category_choice(preselected.into());
        ui.set_new_category_name("".into());
        ui.set_category_dialog_open(true);
    }

    pub(super) fn open_confirm_dialog(
        &mut self,
        title: &str,
        message: &str,
        button: &str,
        pending: Pending,
    ) {
        self.dialog = Some(pending);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_confirm_title(title.into());
            ui.set_confirm_message(message.into());
            ui.set_confirm_button(button.into());
            ui.set_confirm_dialog_open(true);
        }
    }

    /// The category dialog's OK (true) or Cancel (false).
    pub fn category_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_category_dialog_open(false);
        let pending = self.dialog.take();
        if !ok {
            return;
        }
        let typed = ui.get_new_category_name().trim().to_string();
        let chosen = if typed.is_empty() {
            ui.get_category_choice().to_string()
        } else {
            typed
        };
        let category = (!chosen.is_empty()).then_some(chosen.clone());
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(LAST_CATEGORY_SETTING, &chosen)
        {
            tracing::warn!(%error, "could not save the last category");
        }
        match pending {
            Some(Pending::CategoryForAdd(songs)) => {
                let songs = songs
                    .into_iter()
                    .map(|song| LibrarySong {
                        category: category.clone(),
                        ..song
                    })
                    .collect();
                self.adding = Some(AddQueue {
                    songs,
                    current: None,
                    for_all: None,
                    added: 0,
                });
                self.continue_adding();
            }
            Some(Pending::CategoryForMove(id)) => {
                let Some(database) = self.database() else {
                    return;
                };
                let result = match &category {
                    Some(name) => database
                        .category_named(name)
                        .and_then(|category| database.set_song_category(id, Some(category))),
                    None => database.set_song_category(id, None),
                };
                if let Err(error) = result {
                    show_error("Couldn't change the category", &error.to_string());
                }
                self.refresh_library();
            }
            _ => {}
        }
    }

    /// The same-title dialog: 0 Overwrite, 1 Keep both, 2 Skip.
    pub fn conflict_answer(&mut self, choice: i32) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_conflict_dialog_open(false);
        self.dialog = None;
        let choice = match choice {
            0 => OnSameTitle::Overwrite,
            1 => OnSameTitle::KeepBoth,
            _ => OnSameTitle::Skip,
        };
        let for_all = ui.get_conflict_for_all();
        let Some(queue) = &mut self.adding else {
            return;
        };
        if for_all {
            queue.for_all = Some(choice);
        }
        if let Some(song) = queue.current.take() {
            self.store_song(&song, choice);
        }
        self.continue_adding();
    }

    /// The "Are you sure?" dialog.
    pub fn confirm_answer(&mut self, confirmed: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_confirm_dialog_open(false);
        }
        let pending = self.dialog.take();
        if !confirmed {
            return;
        }
        if let Some(Pending::RemoveItem(item_index)) = pending {
            self.apply_item_removal(item_index);
            return;
        }
        let Some(database) = self.database() else {
            return;
        };
        let result = match pending {
            Some(Pending::DeleteSong(id)) => {
                let result = database.delete_song(id);
                if self
                    .viewing
                    .as_ref()
                    .is_some_and(|(viewed, _)| *viewed == id)
                {
                    self.viewing = None;
                    self.show_grid();
                }
                result
            }
            Some(Pending::ClearLibrary) => {
                tracing::info!("clearing the library");
                let result = database.clear_library();
                if self.viewing.take().is_some() {
                    self.show_grid();
                }
                result
            }
            Some(Pending::DeleteCategory(id)) => {
                let result = database.delete_category(id);
                if self.library_filter == CategoryFilter::Category(id) {
                    self.library_filter = CategoryFilter::All;
                }
                result
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            show_error("Couldn't change the library", &error.to_string());
        }
        self.refresh_library();
    }

    /// The rename dialog's Save (true) or Cancel (false).
    pub fn name_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_name_dialog_open(false);
        let pending = self.dialog.take();
        if !ok {
            return;
        }
        if let Some(Pending::RenameItem(item_index)) = pending {
            self.apply_item_rename(item_index, &ui.get_name_dialog_value());
            return;
        }
        if let Some(Pending::RenameSong(id)) = pending {
            self.apply_song_rename(id, &ui.get_name_dialog_value());
            return;
        }
        if let (Some(Pending::RenameCategory(id)), Some(database)) = (pending, self.database()) {
            let name = ui.get_name_dialog_value().to_string();
            if let Err(error) = database.rename_category(id, &name) {
                show_error(
                    "Couldn't rename the category",
                    &format!("{error}. Is there already a category with that name?"),
                );
            }
        }
        self.refresh_library();
    }

    // ---------------------------------------------------------------------
    // Showing the library
    // ---------------------------------------------------------------------

    /// Re-reads categories and songs, and updates the sidebar and Settings.
    fn refresh_library(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let database = match &self.database {
            Ok(database) => database,
            Err(message) => {
                ui.set_library_summary(format!("The library isn't available: {message}").into());
                ui.set_library_details(format!("The library isn't available: {message}").into());
                return;
            }
        };
        self.categories = database.categories().unwrap_or_else(|error| {
            tracing::error!(%error, "could not read the categories");
            Vec::new()
        });
        let mut filters: Vec<slint::SharedString> = vec!["All".into()];
        filters.extend(
            self.categories
                .iter()
                .map(|category| slint::SharedString::from(category.name.as_str())),
        );
        let filter_index = match self.library_filter {
            CategoryFilter::All => 0,
            CategoryFilter::Category(id) => self
                .categories
                .iter()
                .position(|category| category.id == id)
                .map_or(0, |position| position + 1),
        };
        if filter_index == 0 {
            self.library_filter = CategoryFilter::All;
        }
        ui.set_library_filters(ModelRc::new(VecModel::from(filters)));
        ui.set_library_filter_index(filter_index as i32);

        let rows: Vec<CategoryRow> = self
            .categories
            .iter()
            .map(|category| CategoryRow {
                id: category.id as i32,
                name: category.name.clone().into(),
                details: plural(category.song_count, "song").into(),
            })
            .collect();
        ui.set_categories(ModelRc::new(VecModel::from(rows)));

        let total = database.song_count().unwrap_or(0);
        let path = database::default_path()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        ui.set_library_details(
            format!(
                "{} in {}. Saved in {path}",
                plural(total, "song"),
                plural(self.categories.len() as u32, "category")
            )
            .into(),
        );
        self.refresh_songs();
    }

    /// Re-runs the search and fills the sidebar's song list.
    pub(super) fn refresh_songs(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let Some(database) = self.database() else {
            return;
        };
        let started = std::time::Instant::now();
        let songs = match database.search(&self.library_query, self.library_filter) {
            Ok(songs) => songs,
            Err(error) => {
                tracing::error!(%error, "library search failed");
                Vec::new()
            }
        };
        tracing::debug!(
            results = songs.len(),
            elapsed_us = started.elapsed().as_micros(),
            "library search"
        );
        let summary = if self.library_query.trim().is_empty() {
            plural(songs.len() as u32, "song")
        } else {
            plural(songs.len() as u32, "match")
        };
        let rows: Vec<LibraryRow> = songs
            .into_iter()
            .map(|song| LibraryRow {
                id: song.id as i32,
                title: song.title.into(),
                category: song.category.unwrap_or_default().into(),
            })
            .collect();
        ui.set_library_songs(ModelRc::new(VecModel::from(rows)));
        ui.set_library_summary(summary.into());
    }
}

/// "1 song", "3 songs", "0 categories"…
pub(super) fn plural(count: u32, noun: &str) -> String {
    match (count, noun) {
        (1, _) => format!("1 {noun}"),
        (_, "category") => format!("{count} categories"),
        (_, "match") => format!("{count} matches"),
        _ => format!("{count} {noun}s"),
    }
}

#[cfg(test)]
mod tests {
    use super::plural;

    #[test]
    fn plurals() {
        assert_eq!(plural(1, "song"), "1 song");
        assert_eq!(plural(0, "song"), "0 songs");
        assert_eq!(plural(2, "category"), "2 categories");
        assert_eq!(plural(1, "category"), "1 category");
        assert_eq!(plural(5, "match"), "5 matches");
    }
}
