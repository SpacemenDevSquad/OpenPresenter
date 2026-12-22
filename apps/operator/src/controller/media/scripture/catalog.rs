//! Settings → Media → Download Translation…: the pop-up listing what
//! bible.helloao.org offers (ADR-0022). The list is fetched off the window
//! thread the first time it opens, and kept for the session.

use crate::controller::Controller;
use crate::ui;
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// Opens the pop-up, fetching the list if it hasn't been yet.
    pub fn open_translation_dialog(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let dialog = ui.global::<ui::TranslationDialog>();
        dialog.set_search_text("".into());
        dialog.set_error("".into());
        dialog.set_open(true);
        if self.scripture.catalog.is_some() {
            self.show_translations("");
            return;
        }
        dialog.set_loading(true);
        if self.scripture.fetching {
            return;
        }
        self.scripture.fetching = true;
        let spawned = std::thread::Builder::new()
            .name("translation-list".into())
            .spawn(|| {
                let result = scripture::fetch_catalog().map_err(|error| error.to_string());
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.translations_fetched(result);
                    });
                });
            });
        if let Err(error) = spawned {
            self.translations_fetched(Err(error.to_string()));
        }
    }

    /// The list came back, or couldn't be fetched (said in the pop-up).
    fn translations_fetched(&mut self, result: Result<Vec<scripture::Listing>, String>) {
        self.scripture.fetching = false;
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let dialog = ui.global::<ui::TranslationDialog>();
        dialog.set_loading(false);
        match result {
            Ok(listings) => {
                self.scripture.catalog = Some(listings);
                self.show_translations(&dialog.get_search_text());
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't list the Bible translations");
                dialog.set_error(format!("Couldn't get the list: {error}").into());
            }
        }
    }

    /// The search was typed in.
    pub fn search_translations(&mut self, text: &str) {
        self.show_translations(text);
    }

    /// Shows the translations matching `search`, marking those downloaded
    /// or on their way.
    fn show_translations(&mut self, search: &str) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let catalog = self.scripture.catalog.as_deref().unwrap_or_default();
        self.scripture.shown = matching(catalog, search);
        let downloaded = self.translations_had();
        let rows: Vec<ui::TranslationRow> = self
            .scripture
            .shown
            .iter()
            .map(|&place| {
                let listing = &catalog[place];
                ui::TranslationRow {
                    name: listing.name.clone().into(),
                    detail: listing_detail(listing).into(),
                    downloaded: downloaded.contains(&listing.id),
                }
            })
            .collect();
        ui.global::<ui::TranslationDialog>()
            .set_rows(ModelRc::new(VecModel::from(rows)));
    }

    /// A translation was chosen: the pop-up closes and it downloads.
    pub fn choose_translation(&mut self, row: i32) {
        let listing = usize::try_from(row)
            .ok()
            .and_then(|row| self.scripture.shown.get(row))
            .and_then(|&place| self.scripture.catalog.as_ref()?.get(place))
            .cloned();
        self.close_translation_dialog();
        if let Some(listing) = listing {
            self.queue_translation(listing);
        }
    }

    /// Cancel, or a translation was chosen.
    pub fn close_translation_dialog(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::TranslationDialog>().set_open(false);
        }
    }

    /// The translations downloaded (their files' names), downloading or
    /// waiting to.
    fn translations_had(&self) -> Vec<String> {
        let mut had: Vec<String> = database::scripture_folder()
            .ok()
            .and_then(|folder| std::fs::read_dir(folder).ok())
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == scripture::BIBLE_EXTENSION)
            })
            .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
            .collect();
        had.extend(
            self.scripture
                .current
                .iter()
                .map(|(listing, _)| listing.id.clone()),
        );
        had.extend(
            self.scripture
                .queue
                .iter()
                .map(|listing| listing.id.clone()),
        );
        had
    }
}

/// The places in `catalog` of the translations whose name, English name,
/// abbreviation or language has every word of `search` (ignoring
/// capitals), in the catalog's order. An empty search matches all.
pub(crate) fn matching(catalog: &[scripture::Listing], search: &str) -> Vec<usize> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    catalog
        .iter()
        .enumerate()
        .filter(|(_, listing)| {
            let haystack = format!(
                "{} {} {} {}",
                listing.name, listing.english_name, listing.short_name, listing.language_name
            )
            .to_lowercase();
            words.iter().all(|word| haystack.contains(word))
        })
        .map(|(place, _)| place)
        .collect()
}

/// A row's right side: the language and the abbreviation, such as
/// "English · BSB".
pub(crate) fn listing_detail(listing: &scripture::Listing) -> String {
    [listing.language_name.as_str(), listing.short_name.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/scripture/catalog.rs"]
mod tests;
