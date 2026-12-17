//! Categories, and choosing one.

use crate::controller::Controller;
use crate::controller::library::adding::AddQueue;
use crate::controller::library::dialogs::Pending;
use crate::controller::library::sidebar::LAST_CATEGORY_SETTING;
use crate::controller::window::show_error;
use database::CategoryId;
use model::LibraryDeck;
use slint::{ModelRc, VecModel};

impl Controller {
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
        ui.set_category_names(ModelRc::new(VecModel::from(names)));
        ui.set_category_dialog_title(title.into());
        ui.set_category_dialog_message(message.into());
        ui.set_category_dialog_ok(ok.into());
        ui.set_category_choice(preselected.into());
        ui.set_new_category_name("".into());
        ui.set_category_dialog_open(true);
    }

    /// The category dialog's OK (true) or Cancel (false).
    pub fn category_dialog_answer(&mut self, ok: bool) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        ui.set_category_dialog_open(false);
        let pending = self.dialog.take();
        if !ok {
            // Pictures stored for decks that weren't added go (ADR-0009).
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
}
