//! Categories, and choosing one.

use crate::controller::Controller;
use crate::controller::library::adding::AddQueue;
use crate::controller::library::dialogs::Pending;
use crate::controller::library::sidebar::LAST_CATEGORY_SETTING;
use crate::controller::window::show_error;
use crate::ui;
use database::CategoryId;
use model::LibraryDeck;
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// "Add category".
    pub fn create_category(&mut self, name: &str) {
        let Some(database) = self.database() else {
            return;
        };
        if name.trim().is_empty() {
            return;
        }
        if let Some(existing) = existing_category(
            self.categories
                .iter()
                .map(|category| category.name.as_str()),
            name,
        ) {
            show_error(
                "Couldn't add the category",
                &format!("There's already a category named “{existing}”."),
            );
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
            let name_dialog = ui.global::<ui::NameDialog>();
            name_dialog.set_title(format!("Rename “{name}”").into());
            name_dialog.set_value(name.into());
            name_dialog.set_open(true);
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

    pub(crate) fn open_category_dialog(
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
        let category_dialog = ui.global::<ui::CategoryDialog>();
        category_dialog.set_names(ModelRc::new(VecModel::from(names)));
        category_dialog.set_title(title.into());
        category_dialog.set_message(message.into());
        category_dialog.set_ok_text(ok.into());
        category_dialog.set_choice(preselected.into());
        category_dialog.set_new_name("".into());
        category_dialog.set_open(true);
    }

    /// The category dialog's OK (true) or Cancel (false).
    pub fn category_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let category_dialog = ui.global::<ui::CategoryDialog>();
        category_dialog.set_open(false);
        let pending = self.dialog.take();
        if !ok {
            // Pictures stored for decks that weren't added go (ADR-0009).
            self.clean_up_sounds();
            return;
        }
        let typed = category_dialog.get_new_name().trim().to_string();
        let chosen = if typed.is_empty() {
            category_dialog.get_choice().to_string()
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
                self.clear_pasted_lyrics();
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
}

/// The category among `names` that `name` would repeat, compared without
/// the spaces around them or capitals; `None` if it is new.
fn existing_category<'a>(names: impl IntoIterator<Item = &'a str>, name: &str) -> Option<&'a str> {
    let name = name.trim().to_lowercase();
    names
        .into_iter()
        .find(|existing| existing.trim().to_lowercase() == name)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/library/categories.rs"]
mod tests;
