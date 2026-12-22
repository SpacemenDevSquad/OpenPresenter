//! Opening, adding, making, renaming and deleting presentations.

use crate::controller::Controller;
use crate::controller::library::dialogs::Pending;
use crate::controller::window::show_error;
use crate::ui;
use database::{Added, CategoryFilter, DeckId, OnSameTitle};
use model::LibraryDeck;
use slint::ComponentHandle;

impl Controller {
    /// Right-click → Add to Presentation: adds the deck to the end of the
    /// presentation. The live slide stays up.
    pub fn add_library_deck(&mut self, id: DeckId) {
        let Some(deck) = self.read_deck(id) else {
            return;
        };
        self.append_to_presentation(deck);
    }

    /// "+ Add to presentation" on an opened library deck: adds it, then
    /// goes back to the playlist, scrolled to where it was added (the
    /// owner's request).
    pub fn add_viewed_deck(&mut self) {
        if let Some((_, deck)) = self.viewing.clone() {
            self.append_to_presentation(deck);
            self.close_deck_view();
            let added = self.presentation.items.len().saturating_sub(1);
            self.scroll_grid_to(added, None);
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

    /// The Library tab's + (asked for by the owner): an "Untitled" deck
    /// (numbered if taken) with one blank slide and the Settings → Deck
    /// defaults, in the category being viewed; it opens to be edited.
    pub fn new_library_deck(&mut self) {
        let defaults = self.deck_defaults();
        let category = match self.library_filter {
            CategoryFilter::Category(id) => self
                .categories
                .iter()
                .find(|category| category.id == id)
                .map(|category| category.name.clone()),
            _ => None,
        };
        let deck = LibraryDeck {
            title: "Untitled".to_string(),
            category,
            slide_size: defaults.slide_size,
            slides: vec![model::Slide::blank(defaults.slide_size)],
            transition: defaults.transition,
            info: model::DeckInfo::default(),
        };
        let Some(database) = self.database() else {
            return;
        };
        match database.add_deck(&deck, OnSameTitle::KeepBoth) {
            Ok(Added::New(id) | Added::Overwrote(id)) => {
                self.refresh_library();
                self.open_library_deck(id);
            }
            Ok(Added::Skipped) => {}
            Err(error) => show_error("Couldn't make the deck", &error.to_string()),
        }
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
            let name_dialog = ui.global::<ui::NameDialog>();
            name_dialog.set_title(format!("Rename “{}”", deck.title).into());
            name_dialog.set_value(deck.title.into());
            name_dialog.set_open(true);
        }
    }

    pub(crate) fn apply_deck_rename(&mut self, id: DeckId, title: &str) {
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

    pub(crate) fn read_deck(&self, id: DeckId) -> Option<LibraryDeck> {
        match self.database()?.deck(id) {
            Ok(Some(deck)) => Some(deck),
            Ok(None) => None,
            Err(error) => {
                show_error("Couldn't read the deck", &error.to_string());
                None
            }
        }
    }
}
