//! The library (ADR-0008): the sidebar on the Show tab, adding decks (with
//! the category and same-title prompts), and Settings → Library.
//!
//! Dialogs are part of the window, so they don't block: opening one stores
//! what it is for in [`Pending`], and its answer comes back through one of
//! the `*_answer` methods.

use super::{Controller, show_error};
use crate::{CategoryRow, LibraryRow};
use database::{Added, CategoryFilter, CategoryId, Database, DeckId, OnSameTitle};
use model::LibraryDeck;
use slint::{ModelRc, VecModel};
use std::collections::VecDeque;

/// Setting: whether the library sidebar is open ("true"/"false").
const SIDEBAR_OPEN_SETTING: &str = "library.sidebar_open";

/// Setting: the category last chosen when adding decks ("" for none).
const LAST_CATEGORY_SETTING: &str = "library.last_category";

/// Settings key: the theme last chosen for a text import (its name; empty
/// for none), offered first next time.
const LAST_THEME_SETTING: &str = "import.last_theme";

/// Size of the theme dialog's preview (16:9; other shapes get bars).
const IMPORT_PREVIEW_SIZE: (u32, u32) = (480, 270);

/// What an open library dialog is for.
pub(super) enum Pending {
    /// Choosing a category for decks about to be added.
    CategoryForAdd(Vec<LibraryDeck>),
    /// Choosing a theme for text files about to be imported (ADR-0026):
    /// the files, and the themes offered (those with an import box).
    ThemeForImport(Vec<std::path::PathBuf>, Vec<model::Theme>),
    /// Choosing a new category for one deck.
    CategoryForMove(DeckId),
    /// A same-title question about the queue's current deck.
    SameTitle,
    /// "Are you sure?" before deleting a deck.
    DeleteDeck(DeckId),
    /// "Are you sure?" before clearing the library.
    ClearLibrary,
    /// "Are you sure?" before deleting a category.
    DeleteCategory(CategoryId),
    /// Typing a new name for a category.
    RenameCategory(CategoryId),
    /// Typing a new title for a library deck.
    RenameDeck(DeckId),
    /// Typing a new title for a presentation item.
    RenameItem(usize),
    /// "Are you sure?" before removing an item from the presentation.
    RemoveItem(usize),
}

/// Decks being added to the library one by one, pausing to ask when a
/// title already exists.
pub(super) struct AddQueue {
    decks: VecDeque<LibraryDeck>,
    /// The deck waiting for a same-title answer.
    current: Option<LibraryDeck>,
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
        self.show_deck_defaults();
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
        self.refresh_decks();
    }

    /// The category filter changed: 0 is all decks, then each category in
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
        self.refresh_decks();
    }

    /// Right-click → Add to Presentation: adds the deck to the end of the
    /// presentation. The live slide stays up.
    pub fn add_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        self.append_to_presentation(deck);
    }

    /// "+ Add to presentation" on an opened library deck.
    pub fn add_viewed_deck(&mut self) {
        if let Some((_, deck)) = self.viewing.clone() {
            self.append_to_presentation(deck);
        }
    }

    fn append_to_presentation(&mut self, deck: LibraryDeck) {
        tracing::info!(title = %deck.title, "added a library deck to the presentation");
        self.presentation.items.push(deck.to_item());
        self.mark_presentation_edited();
        self.send_presentation(true);
        self.presentation_changed();
    }

    /// A click on a deck: shows it in the grid (not live) and in the
    /// editor.
    pub fn open_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        self.deck_history.reset(deck.clone());
        self.viewing = Some((id, deck));
        self.show_grid();
    }

    /// "Back to presentation".
    pub fn close_deck_view(&mut self) {
        self.viewing = None;
        self.show_grid();
    }

    /// Right-click → Duplicate: a copy in the library, titled `Title [1]`
    /// (or the next free number), in the same category.
    pub fn duplicate_library_deck(&mut self, id: DeckId) {
        let Some(database) = self.database() else {
            return;
        };
        match database.duplicate_deck(id) {
            Ok(_) => self.refresh_library(),
            Err(error) => show_error("Couldn't duplicate the deck", &error.to_string()),
        }
    }

    /// Right-click → Rename…: asks for the deck's new title.
    pub fn rename_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        self.dialog = Some(Pending::RenameDeck(id));
        if let Some(ui) = self.ui.upgrade() {
            ui.set_name_dialog_title(format!("Rename “{}”", deck.title).into());
            ui.set_name_dialog_value(deck.title.into());
            ui.set_name_dialog_open(true);
        }
    }

    fn apply_deck_rename(&mut self, id: DeckId, title: &str) {
        let Some(database) = self.database() else {
            return;
        };
        if let Err(error) = database.rename_deck(id, title) {
            show_error("Couldn't rename the deck", &error.to_string());
            return;
        }
        if let Some((viewed, deck)) = &mut self.viewing
            && *viewed == id
        {
            title.trim().clone_into(&mut deck.title);
            self.show_grid();
        }
        self.refresh_decks();
    }

    /// Right-click → Change category….
    pub fn change_deck_category(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        let current = deck.category.clone().unwrap_or_default();
        self.open_category_dialog(
            "Change category",
            &format!("Choose a category for “{}”, or none.", deck.title),
            "Move",
            &current,
            Pending::CategoryForMove(id),
        );
    }

    /// Right-click → Export…: saves the deck as a `.opd` file (ADR-0020),
    /// named after it.
    pub fn export_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export deck")
            .add_filter("OpenPresenter deck", &[presentation_file::DECK_EXTENSION])
            .set_file_name(format!(
                "{}.{}",
                file_name_safe(&deck.title),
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
        match presentation_file::save_deck(&path, &deck, &images) {
            Ok(()) => {
                tracing::info!(file = %path.display(), title = %deck.title, "exported a deck")
            }
            Err(error) => show_error("Couldn't export the deck", &error.to_string()),
        }
    }

    /// File → Import to Library → OpenPresenter Deck…: adds `.opd` files to
    /// the library, after choosing a category.
    pub fn file_import_deck(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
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
    pub(super) fn import_deck_files(&mut self, paths: Vec<std::path::PathBuf>) {
        let mut decks = Vec::new();
        for path in paths {
            match presentation_file::load_deck(&path) {
                Ok((deck, images)) => {
                    // Pictures a skipped deck brought are removed once
                    // adding ends (ADR-0023).
                    self.store_images(&images);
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

    /// Right-click → Delete….
    pub fn delete_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        self.open_confirm_dialog(
            &format!("Delete “{}”?", deck.title),
            "It is removed from the library. Presentations that already contain it keep their copy.",
            "Delete",
            Pending::DeleteDeck(id),
        );
    }

    fn read_deck(&self, id: DeckId) -> Option<LibraryDeck> {
        match self.database()?.deck(id) {
            Ok(Some(deck)) => Some(deck),
            Ok(None) => None,
            Err(error) => {
                show_error("Couldn't read the deck", &error.to_string());
                None
            }
        }
    }

    // ---------------------------------------------------------------------
    // Adding decks
    // ---------------------------------------------------------------------

    /// File → Import to Library → Text File…: each text file becomes a
    /// library deck, after choosing a category. Song lyrics (a CCLI
    /// SongSelect download, say) get sections, song details and a Title
    /// slide (ADR-0022).
    pub fn file_import_text(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Import text files to the library")
            .add_filter("Text", &["txt"])
            .pick_files()
        else {
            return;
        };
        self.import_text_files(paths);
    }

    /// Imports text files as library decks, after choosing a category.
    pub(super) fn import_text_files(&mut self, paths: Vec<std::path::PathBuf>) {
        if paths.is_empty() {
            return;
        }
        // With themes that can receive imported text, ask which to use,
        // with a preview (ADR-0026, ADR-0027); otherwise import the usual
        // way.
        let themes: Vec<model::Theme> = self
            .database()
            .and_then(|database| database.designs(database::DesignKind::Theme).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|(_, theme)| theme)
            .filter(|theme| theme.import_box().is_some())
            .collect();
        if themes.is_empty() {
            self.import_text_files_with(paths, None);
            return;
        }
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_THEME_SETTING).ok().flatten())
            .unwrap_or_default();
        // The dropdown lists "No theme" first, then the themes.
        let choice = themes
            .iter()
            .position(|theme| theme.name == last)
            .map_or(0, |index| index + 1);
        if let Some(ui) = self.ui.upgrade() {
            let mut names = vec![slint::SharedString::from("No theme")];
            names.extend(
                themes
                    .iter()
                    .map(|theme| slint::SharedString::from(theme.name.as_str())),
            );
            ui.set_theme_names(ModelRc::new(VecModel::from(names)));
            ui.set_theme_choice(choice as i32);
            ui.set_has_import_preview(false);
            ui.set_theme_dialog_open(true);
        }
        self.dialog = Some(Pending::ThemeForImport(paths, themes));
        self.show_import_preview(choice);
    }

    /// The theme dropdown changed: shows the preview in that theme.
    pub fn theme_choice_changed(&mut self, choice: usize) {
        self.show_import_preview(choice);
    }

    /// The theme dialog was answered: imports the files with the chosen
    /// theme (or none), or nothing if cancelled.
    pub fn theme_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_theme_dialog_open(false);
        let Some(Pending::ThemeForImport(paths, themes)) = self.dialog.take() else {
            return;
        };
        if !ok {
            return;
        }
        let theme = usize::try_from(ui.get_theme_choice())
            .ok()
            .and_then(|choice| choice.checked_sub(1))
            .and_then(|index| themes.into_iter().nth(index));
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(
                LAST_THEME_SETTING,
                theme.as_ref().map_or("", |theme| theme.name.as_str()),
            )
        {
            tracing::warn!(%error, "could not save the last import theme");
        }
        self.import_text_files_with(paths, theme);
    }

    /// The import preview was drawn.
    pub(super) fn import_preview_drawn(
        &mut self,
        serial: u64,
        image: &slide_render::RenderedSlide,
    ) {
        if serial != self.import_preview {
            return;
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.set_import_preview(super::to_slint_image(image));
            ui.set_has_import_preview(true);
        }
    }

    /// Draws one of the middle slides of the first file being imported,
    /// in dropdown choice `choice` (0: no theme), for the theme dialog.
    fn show_import_preview(&mut self, choice: usize) {
        let Some(Pending::ThemeForImport(paths, themes)) = &self.dialog else {
            return;
        };
        let theme = choice.checked_sub(1).and_then(|index| themes.get(index));
        let Some(path) = paths.first() else {
            return;
        };
        let (caption, deck) = match self.text_deck(path, theme) {
            Ok(deck) if !deck.slides.is_empty() => {
                let middle = deck.slides.len() / 2;
                let caption = format!(
                    "{}: slide {} of {}",
                    deck.title,
                    middle + 1,
                    deck.slides.len()
                );
                (caption, Some((deck, middle)))
            }
            Ok(_) => ("The file has no slides.".to_string(), None),
            Err(error) => (error, None),
        };
        self.import_preview += 1;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_import_preview_caption(caption.into());
            if deck.is_none() {
                ui.set_has_import_preview(false);
            }
        }
        if let Some((deck, middle)) = deck {
            self.previews.request(crate::previews::Job {
                purpose: crate::previews::Purpose::ImportPreview {
                    serial: self.import_preview,
                },
                slide: deck.slides[middle].clone(),
                slide_size: deck.slide_size,
                caret_box: None,
                width: IMPORT_PREVIEW_SIZE.0,
                height: IMPORT_PREVIEW_SIZE.1,
            });
        }
    }

    /// Imports text files, with `theme`'s look if one was chosen.
    fn import_text_files_with(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        theme: Option<model::Theme>,
    ) {
        let mut decks = Vec::new();
        for path in paths {
            match self.text_deck(&path, theme.as_ref()) {
                Ok(deck) if deck.slides.is_empty() => show_error(
                    "Nothing to import",
                    &format!("{} has no slides (it is empty).", path.display()),
                ),
                Ok(deck) => decks.push(deck),
                Err(error) => show_error("Couldn't import the file", &error),
            }
        }
        self.ask_category_and_add(decks);
    }

    /// A text file as a new deck. With a theme, each slide is a copy of the
    /// theme with the slide's text in its import box, at most that box's
    /// number of lines, at the theme's size (ADR-0026). Without one,
    /// slides get two lines (ADR-0027). Other settings come from Settings
    /// → Deck.
    fn text_deck(
        &self,
        path: &std::path::Path,
        theme: Option<&model::Theme>,
    ) -> Result<LibraryDeck, String> {
        let defaults = self.deck_defaults();
        let size = theme.map_or(defaults.slide_size, |theme| theme.slide_size);
        let options = import_text::Options {
            size,
            lines_per_slide: theme.and_then(model::Design::import_box).map_or(
                super::deck_defaults::DEFAULT_LINES_PER_SLIDE,
                |(_, lines)| lines as usize,
            ),
            title_slide: defaults.title_slide,
        };
        let item =
            import_text::read_text_file(path, &options).map_err(|error| error.to_string())?;
        Ok(LibraryDeck {
            title: item.title,
            category: None,
            slide_size: size,
            slides: match theme {
                Some(theme) => themed(theme, item.slides),
                None => item.slides,
            },
            fade_ms: Some(defaults.fade_ms),
            info: item.info,
        })
    }

    /// ⋯ → Add to Library… next to an item's title: adds it to the library.
    pub fn add_item_to_library(&mut self, item_index: usize) {
        // Dividers aren't decks; their menu doesn't offer this.
        let Some(item) = self
            .presentation
            .items
            .get(item_index)
            .filter(|item| !item.is_divider())
        else {
            return;
        };
        if let Some(deck) = LibraryDeck::from_item(item) {
            self.ask_category_and_add(vec![deck]);
        }
    }

    pub(super) fn ask_category_and_add(&mut self, decks: Vec<LibraryDeck>) {
        if decks.is_empty() || self.database().is_none() {
            if let Err(message) = &self.database {
                show_error("The library isn't available", message);
            }
            return;
        }
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_CATEGORY_SETTING).ok().flatten())
            .unwrap_or_default();
        let message = match decks.as_slice() {
            [deck] => format!(
                "Add “{}” to the library in which category? Choose none to leave it without one.",
                deck.title
            ),
            _ => format!(
                "Add {} decks to the library in which category? Choose none to leave them without one.",
                decks.len()
            ),
        };
        self.open_category_dialog(
            "Add to library",
            &message,
            "Add",
            &last,
            Pending::CategoryForAdd(decks),
        );
    }

    /// Adds decks to the library one by one. Stops at a deck whose title
    /// already exists to ask, unless an answer "for all" was given.
    fn continue_adding(&mut self) {
        loop {
            let Some(queue) = &mut self.adding else {
                return;
            };
            let Some(deck) = queue.decks.pop_front() else {
                let added = queue.added;
                self.adding = None;
                tracing::info!(added, "finished adding decks to the library");
                self.refresh_library();
                // Pictures of skipped decks go (ADR-0023).
                self.clean_up_images();
                return;
            };
            let Some(database) = self.database.as_ref().ok() else {
                self.adding = None;
                return;
            };
            let exists = matches!(database.deck_with_title(&deck.title), Ok(Some(_)));
            let choice = match (exists, queue.for_all) {
                (false, _) => OnSameTitle::Skip,
                (true, Some(choice)) => choice,
                (true, None) => {
                    let remaining = queue
                        .decks
                        .iter()
                        .filter(|other| {
                            matches!(database.deck_with_title(&other.title), Ok(Some(_)))
                        })
                        .count();
                    let title = deck.title.clone();
                    queue.current = Some(deck);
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
            self.store_deck(&deck, choice);
        }
    }

    fn store_deck(&mut self, deck: &LibraryDeck, choice: OnSameTitle) {
        let Some(database) = self.database.as_ref().ok() else {
            return;
        };
        match database.add_deck(deck, choice) {
            Ok(Added::New(_) | Added::Overwrote(_)) => {
                if let Some(queue) = &mut self.adding {
                    queue.added += 1;
                }
            }
            Ok(Added::Skipped) => {}
            Err(error) => show_error("Couldn't add the deck", &error.to_string()),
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
        let images = self.images_of(library.decks.iter().flat_map(|deck| &deck.slides));
        match presentation_file::save_library(&path, &library, &images) {
            Ok(()) => tracing::info!(
                file = %path.display(),
                decks = library.decks.len(),
                "exported the library"
            ),
            Err(error) => show_error("Couldn't export the library", &error.to_string()),
        }
    }

    /// "Import library…": adds every deck of a `.oplib` file, asking about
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
            Ok((library, images)) => {
                self.store_images(&images);
                library
            }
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
        tracing::info!(file = %path.display(), decks = library.decks.len(), "importing a library");
        self.adding = Some(AddQueue {
            decks: library.decks.into(),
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
            .and_then(|database| database.deck_count().ok())
            .unwrap_or(0);
        self.open_confirm_dialog(
            "Clear the whole library?",
            &format!(
                "All {count} decks are deleted from the library. This can't be undone; export \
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
            "Its {} decks stay in the library, with no category.",
            category.deck_count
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
            // Pictures stored for decks that weren't added go (ADR-0023).
            self.clean_up_images();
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
            Some(Pending::CategoryForAdd(decks)) => {
                let decks = decks
                    .into_iter()
                    .map(|deck| LibraryDeck {
                        category: category.clone(),
                        ..deck
                    })
                    .collect();
                self.adding = Some(AddQueue {
                    decks,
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
                        .and_then(|category| database.set_deck_category(id, Some(category))),
                    None => database.set_deck_category(id, None),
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
        if let Some(deck) = queue.current.take() {
            self.store_deck(&deck, choice);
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
            Some(Pending::DeleteDeck(id)) => {
                let result = database.delete_deck(id);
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
        // Pictures only deleted decks used go (ADR-0023).
        self.clean_up_images();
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
        if let Some(Pending::RenameDeck(id)) = pending {
            self.apply_deck_rename(id, &ui.get_name_dialog_value());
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

    /// Re-reads categories and decks, and updates the sidebar and Settings.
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
                details: plural(category.deck_count, "deck").into(),
            })
            .collect();
        ui.set_categories(ModelRc::new(VecModel::from(rows)));

        let total = database.deck_count().unwrap_or(0);
        let path = database::default_path()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        ui.set_library_details(
            format!(
                "{} in {}. Saved in {path}",
                plural(total, "deck"),
                plural(self.categories.len() as u32, "category")
            )
            .into(),
        );
        self.refresh_decks();
    }

    /// Re-runs the search and fills the sidebar's deck list.
    pub(super) fn refresh_decks(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let Some(database) = self.database() else {
            return;
        };
        let started = std::time::Instant::now();
        let decks = match database.search(&self.library_query, self.library_filter) {
            Ok(decks) => decks,
            Err(error) => {
                tracing::error!(%error, "library search failed");
                Vec::new()
            }
        };
        tracing::debug!(
            results = decks.len(),
            elapsed_us = started.elapsed().as_micros(),
            "library search"
        );
        let summary = if self.library_query.trim().is_empty() {
            plural(decks.len() as u32, "deck")
        } else {
            plural(decks.len() as u32, "match")
        };
        let rows: Vec<LibraryRow> = decks
            .into_iter()
            .map(|deck| LibraryRow {
                id: deck.id as i32,
                title: deck.title.into(),
                category: deck.category.unwrap_or_default().into(),
            })
            .collect();
        ui.set_library_decks(ModelRc::new(VecModel::from(rows)));
        ui.set_library_summary(summary.into());
    }
}

/// "1 deck", "3 decks", "0 categories"…
pub(super) fn plural(count: u32, noun: &str) -> String {
    match (count, noun) {
        (1, _) => format!("1 {noun}"),
        (_, "category") => format!("{count} categories"),
        (_, "match") => format!("{count} matches"),
        _ => format!("{count} {noun}s"),
    }
}

/// `title` as a file name: characters that file systems refuse become
/// dashes.
fn file_name_safe(title: &str) -> String {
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
        "Deck".to_string()
    } else {
        name
    }
}

/// `slides` in `theme`'s look: each a copy of the theme with the slide's
/// text in its import box, keeping the slide's label and whether it is
/// disabled (ADR-0026).
fn themed(theme: &model::Theme, slides: Vec<model::Slide>) -> Vec<model::Slide> {
    slides
        .into_iter()
        .map(|slide| match theme.slide_with_text(&slide.text()) {
            Some(mut themed) => {
                themed.label = slide.label;
                themed.disabled = slide.disabled;
                themed
            }
            None => slide,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{file_name_safe, plural};

    /// A song in SongSelect's layout (made up for the tests) imported with a theme:
    /// every slide is the theme with the song's lines in its import box.
    #[test]
    fn a_text_import_takes_the_themes_look() {
        use model::{Element, SlideSize, TextBox};
        let size = SlideSize::STANDARD;
        let mut theme = model::Theme::new("Worship");
        theme.slide_size = size;
        theme
            .slide
            .elements
            .push(Element::Rectangle(model::Rectangle::new_on(size)));
        let mut lyrics = TextBox::filling(size, "Sample");
        lyrics.style.font_size = 50;
        lyrics.import_lines = Some(4);
        theme.slide.elements.push(Element::Text(lyrics));

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/import-text/tests/fixtures/morning-light-songselect.txt");
        let (_, lines) = theme.import_box().expect("has an import box");
        let options = import_text::Options {
            size: theme.slide_size,
            lines_per_slide: lines as usize,
            title_slide: false,
        };
        let item = import_text::read_text_file(&path, &options).expect("reads");
        let slides = super::themed(&theme, item.slides.clone());
        assert_eq!(slides.len(), 4, "one slide per 4-line verse");
        for (slide, original) in slides.iter().zip(&item.slides) {
            assert_eq!(slide.elements.len(), 2, "the theme's rectangle is kept");
            let Element::Text(text_box) = &slide.elements[1] else {
                panic!("the import box");
            };
            assert_eq!(text_box.text, original.text());
            assert_eq!(text_box.style.font_size, 50, "the box's style");
            assert_eq!(text_box.import_lines, None);
            assert_eq!(slide.label, original.label, "sections are kept");
        }
        assert!(
            slides[0]
                .text()
                .starts_with("The morning light comes over the hill")
        );
    }

    #[test]
    fn plurals() {
        assert_eq!(plural(1, "deck"), "1 deck");
        assert_eq!(plural(0, "deck"), "0 decks");
        assert_eq!(plural(2, "category"), "2 categories");
        assert_eq!(plural(1, "category"), "1 category");
        assert_eq!(plural(5, "match"), "5 matches");
    }

    #[test]
    fn deck_titles_become_safe_file_names() {
        assert_eq!(file_name_safe("Amazing Grace"), "Amazing Grace");
        assert_eq!(
            file_name_safe("Psalm 90 / Satisfy: Us?"),
            "Psalm 90 - Satisfy- Us-"
        );
        assert_eq!(file_name_safe("  "), "Deck");
    }
}
