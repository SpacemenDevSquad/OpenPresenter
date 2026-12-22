//! Adding several presentations, asking when a title is taken.

use crate::controller::Controller;
use crate::controller::library::dialogs::Pending;
use crate::controller::library::sidebar::LAST_CATEGORY_SETTING;
use crate::controller::window::show_error;
use crate::ui;
use database::{Added, OnSameTitle};
use model::LibraryDeck;
use slint::ComponentHandle;
use std::collections::VecDeque;

/// Decks being added to the library one by one, pausing to ask when a
/// title already exists.
pub(crate) struct AddQueue {
    pub(crate) decks: VecDeque<LibraryDeck>,
    /// The deck waiting for a same-title answer.
    pub(crate) current: Option<LibraryDeck>,
    /// An answer given "for all the others".
    pub(crate) for_all: Option<OnSameTitle>,
    pub(crate) added: u32,
}

impl Controller {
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

    pub(crate) fn ask_category_and_add(&mut self, decks: Vec<LibraryDeck>) {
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
    pub(crate) fn continue_adding(&mut self) {
        loop {
            let Some(queue) = &mut self.adding else {
                return;
            };
            let Some(deck) = queue.decks.pop_front() else {
                let added = queue.added;
                self.adding = None;
                tracing::info!(added, "finished adding decks to the library");
                self.refresh_library();
                // Pictures of skipped decks go (ADR-0009).
                self.clean_up_sounds();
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
                        let conflict_dialog = ui.global::<ui::ConflictDialog>();
                        conflict_dialog.set_title(title.into());
                        conflict_dialog.set_remaining(remaining as i32);
                        conflict_dialog.set_for_all(false);
                        conflict_dialog.set_open(true);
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

    /// The same-title dialog: 0 Overwrite, 1 Keep both, 2 Skip.
    pub fn conflict_answer(&mut self, choice: i32) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let conflict_dialog = ui.global::<ui::ConflictDialog>();
        conflict_dialog.set_open(false);
        self.dialog = None;
        let choice = match choice {
            0 => OnSameTitle::Overwrite,
            1 => OnSameTitle::KeepBoth,
            _ => OnSameTitle::Skip,
        };
        let for_all = conflict_dialog.get_for_all();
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
}
