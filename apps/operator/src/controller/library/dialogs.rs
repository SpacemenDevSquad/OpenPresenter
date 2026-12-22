//! The library's questions, and their answers.

use crate::controller::Controller;
use crate::controller::library::text_import::Lyrics;
use crate::controller::window::show_error;
use crate::ui;
use database::{CategoryFilter, CategoryId, DeckId};
use model::LibraryDeck;
use slint::ComponentHandle;

/// What an open library dialog is for.
pub(crate) enum Pending {
    /// Choosing a category for decks about to be added.
    CategoryForAdd(Vec<LibraryDeck>),
    /// Choosing a theme for lyrics about to be imported (ADR-0010): the
    /// songs, and the themes offered (those with an import box).
    ThemeForImport(Vec<Lyrics>, Vec<model::Theme>),
    /// Choosing a theme to apply to slides of what the grid shows
    /// (ADR-0010), and the themes offered.
    ThemeForSlides(Vec<usize>, Vec<model::Theme>),
    /// Choosing a new category for one deck.
    CategoryForMove(DeckId),
    /// A same-title question about the queue's current deck.
    SameTitle,
    /// "Are you sure?" before deleting a deck.
    DeleteDeck(DeckId),
    /// "Are you sure?" before deleting a macro (ADR-0014).
    DeleteMacro(database::MacroId),
    /// "Are you sure?" before clearing the library.
    ClearLibrary,
    /// "Are you sure?" before deleting a category.
    DeleteCategory(CategoryId),
    /// Typing a new name for a category.
    RenameCategory(CategoryId),
    /// Typing a new name for the display with this label.
    RenameDisplay(String),
    /// Typing a new title for a library deck.
    RenameDeck(DeckId),
    /// Typing a new title for a presentation item.
    RenameItem(usize),
    /// "Are you sure?" before removing an item from the presentation.
    RemoveItem(usize),
}

impl Controller {
    pub(crate) fn open_confirm_dialog(
        &mut self,
        title: &str,
        message: &str,
        button: &str,
        pending: Pending,
    ) {
        self.dialog = Some(pending);
        if let Some(ui) = self.ui.upgrade() {
            let confirm_dialog = ui.global::<ui::ConfirmDialog>();
            confirm_dialog.set_title(title.into());
            confirm_dialog.set_message(message.into());
            confirm_dialog.set_button(button.into());
            confirm_dialog.set_open(true);
        }
    }

    /// The "Are you sure?" dialog.
    pub fn confirm_answer(&mut self, confirmed: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::ConfirmDialog>().set_open(false);
        }
        let pending = self.dialog.take();
        if !confirmed {
            return;
        }
        if let Some(Pending::RemoveItem(item_index)) = pending {
            self.apply_item_removal(item_index);
            return;
        }
        if let Some(Pending::DeleteMacro(id)) = pending {
            self.delete_macro(id);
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
        // Pictures only deleted decks used go (ADR-0009).
        self.clean_up_sounds();
    }

    /// The rename dialog's Save (true) or Cancel (false).
    pub fn name_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let name_dialog = ui.global::<ui::NameDialog>();
        name_dialog.set_open(false);
        let pending = self.dialog.take();
        if !ok {
            return;
        }
        if let Some(Pending::RenameItem(item_index)) = pending {
            self.apply_item_rename(item_index, &name_dialog.get_value());
            return;
        }
        if let Some(Pending::RenameDisplay(label)) = &pending {
            self.apply_display_rename(label, &name_dialog.get_value());
            return;
        }
        if let Some(Pending::RenameDeck(id)) = pending {
            self.apply_deck_rename(id, &name_dialog.get_value());
            return;
        }
        if let (Some(Pending::RenameCategory(id)), Some(database)) = (pending, self.database()) {
            let name = name_dialog.get_value().to_string();
            if let Err(error) = database.rename_category(id, &name) {
                show_error(
                    "Couldn't rename the category",
                    &format!("{error}. Is there already a category with that name?"),
                );
            }
        }
        self.refresh_library();
    }
}
