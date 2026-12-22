//! The Library tab of the sidebar.

use crate::controller::Controller;
use crate::controller::library::plural;
use crate::ui;
use crate::ui::{CategoryRow, LibraryRow};
use database::CategoryFilter;
use slint::{ComponentHandle, ModelRc, VecModel};

/// Setting: whether the library sidebar is open ("true"/"false").
const SIDEBAR_OPEN_SETTING: &str = "library.sidebar_open";

/// Setting: the category last chosen when adding decks ("" for none).
pub(crate) const LAST_CATEGORY_SETTING: &str = "library.last_category";

impl Controller {
    /// Reads the saved sidebar state and fills the library. Called once the
    /// window exists.
    pub fn start_library(&mut self) {
        self.show_slide_sizes();
        self.show_deck_defaults();
        if let Some(database) = self.database() {
            self.library_open = database
                .setting(SIDEBAR_OPEN_SETTING)
                .ok()
                .flatten()
                .is_none_or(|value| value == "true");
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::Library>().set_open(self.library_open);
        }
        self.restore_sizes();
        self.restore_quick_menu();
        self.restore_ui_theme();
        self.refresh_library();
    }

    /// Opens or closes the sidebar, and remembers it.
    pub fn toggle_library(&mut self) {
        self.library_open = !self.library_open;
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::Library>().set_open(self.library_open);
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

    /// Re-reads categories and decks, and updates the sidebar and Settings.
    pub(crate) fn refresh_library(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let database = match &self.database {
            Ok(database) => database,
            Err(message) => {
                ui.global::<ui::Library>()
                    .set_summary(format!("The library isn't available: {message}").into());
                ui.global::<ui::Library>()
                    .set_details(format!("The library isn't available: {message}").into());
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
        ui.global::<ui::Library>()
            .set_filters(ModelRc::new(VecModel::from(filters)));
        ui.global::<ui::Library>()
            .set_filter_index(filter_index as i32);

        let rows: Vec<CategoryRow> = self
            .categories
            .iter()
            .map(|category| CategoryRow {
                id: category.id as i32,
                name: category.name.clone().into(),
                details: plural(category.deck_count, "deck").into(),
            })
            .collect();
        ui.global::<ui::Library>()
            .set_categories(ModelRc::new(VecModel::from(rows)));

        let total = database.deck_count().unwrap_or(0);
        let place = database::Place::here().ok();
        let path = place
            .as_ref()
            .map(|place| place.folder().display().to_string())
            .unwrap_or_default();
        ui.global::<ui::Library>().set_in_default_folder(
            place.is_none_or(|place| place.folder() == place.default_folder()),
        );
        ui.global::<ui::Library>().set_details(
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
    pub(crate) fn refresh_decks(&mut self) {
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
        ui.global::<ui::Library>()
            .set_decks(ModelRc::new(VecModel::from(rows)));
        ui.global::<ui::Library>().set_summary(summary.into());
    }
}
