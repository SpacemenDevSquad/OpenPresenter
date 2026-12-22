//! The library (ADR-0004): the sidebar on the Show tab, adding decks (with
//! the category and same-title prompts), and Settings → Library.
//!
//! Dialogs are part of the window, so they don't block: opening one stores
//! what it is for in [`Pending`](crate::controller::library::dialogs::Pending), and its answer comes back through one of
//! the `*_answer` methods.

pub(crate) mod adding;
pub(crate) mod categories;
pub(crate) mod changing;
pub(crate) mod decks;
pub(crate) mod dialogs;
pub(crate) mod files;
pub(crate) mod sidebar;
pub(crate) mod text_import;
pub(crate) mod verses;

use super::Controller;
use database::Database;

impl Controller {
    pub(crate) fn database(&self) -> Option<&Database> {
        self.database.as_ref().ok()
    }
}

/// "1 deck", "3 decks", "0 categories"…
pub(crate) fn plural(count: u32, noun: &str) -> String {
    match (count, noun) {
        (1, _) => format!("1 {noun}"),
        (_, "category") => format!("{count} categories"),
        (_, "match") => format!("{count} matches"),
        _ => format!("{count} {noun}s"),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/library.rs"]
mod tests;
