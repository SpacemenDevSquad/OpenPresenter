//! Settings → Media → Download Translation…: the pop-up listing what
//! bible.helloao.org offers (ADR-0022). The list is fetched off the window
//! thread the first time it opens, and kept for the session.

use crate::controller::Controller;
use crate::ui;
use slint::{ComponentHandle, ModelRc, VecModel};

/// What the pop-up shows.
struct Shown {
    pub(crate) loading: bool,
    /// Said in the middle instead of a list.
    pub(crate) message: String,
    /// The places in the list that match the search.
    pub(crate) places: Vec<usize>,
    pub(crate) rows: Vec<ui::TranslationRow>,
}

impl Controller {
    /// Opens the pop-up, fetching the list if it hasn't been yet.
    pub fn open_translation_dialog(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let dialog = ui.global::<ui::TranslationDialog>();
        dialog.set_search_text("".into());
        dialog.set_open(true);
        // A list that failed is tried again.
        self.scripture.catalog_error = None;
        self.fetch_catalog_if_needed();
        self.refresh_translations();
    }

    fn fetch_catalog_if_needed(&mut self) {
        let scripture = &mut self.scripture;
        if scripture.catalog.is_some() || scripture.fetching || scripture.catalog_error.is_some() {
            return;
        }
        scripture.fetching = true;
        let spawned = std::thread::Builder::new()
            .name("translation-list".into())
            .spawn(|| {
                let result = scripture::fetch_catalog()
                    .map(|mut listings| {
                        scripture::language_first(&mut listings, &system_language(), |listing| {
                            &listing.language
                        });
                        listings
                    })
                    .map_err(|error| super::problem("Couldn't get the list", &error));
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.translations_fetched(result);
                    });
                });
            });
        if let Err(error) = spawned {
            self.translations_fetched(Err(format!("Couldn't get the list: {error}")));
        }
    }

    /// The Free Bible API's list came back, or couldn't be fetched.
    fn translations_fetched(&mut self, result: Result<Vec<scripture::Listing>, String>) {
        self.scripture.fetching = false;
        match result {
            Ok(listings) => self.scripture.catalog = Some(listings),
            Err(error) => {
                tracing::warn!(%error, "couldn't list the Bible translations");
                self.scripture.catalog_error = Some(error);
            }
        }
        self.refresh_translations();
    }

    /// The search was typed in.
    pub fn search_translations(&mut self, _text: &str) {
        self.refresh_translations();
    }

    /// Shows the pop-up's state: loading, a message, or the translations
    /// matching the search.
    pub(crate) fn refresh_translations(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let dialog = ui.global::<ui::TranslationDialog>();
        let search = dialog.get_search_text();
        let shown = self.free_bible_shown(&search);
        self.scripture.shown = shown.places;
        dialog.set_loading(shown.loading);
        dialog.set_error(shown.message.into());
        dialog.set_rows(ModelRc::new(VecModel::from(shown.rows)));
    }

    /// The Free Bible API's translations matching `search`, marking those
    /// downloaded or on their way.
    fn free_bible_shown(&self, search: &str) -> Shown {
        let scripture = &self.scripture;
        let Some(catalog) = &scripture.catalog else {
            return Shown {
                loading: scripture.catalog_error.is_none(),
                message: scripture.catalog_error.clone().unwrap_or_default(),
                places: Vec::new(),
                rows: Vec::new(),
            };
        };
        let places = matching(catalog, search, |listing| {
            [
                &listing.name,
                &listing.english_name,
                &listing.short_name,
                &listing.language_name,
            ]
            .map(String::as_str)
            .join(" ")
        });
        let had = self.translations_had();
        let rows = places
            .iter()
            .map(|&place| {
                let listing = &catalog[place];
                ui::TranslationRow {
                    name: listing.name.clone().into(),
                    detail: listing_detail(&listing.language_name, &listing.short_name).into(),
                    downloaded: had.contains(&listing.id),
                }
            })
            .collect();
        Shown {
            loading: false,
            message: String::new(),
            places,
            rows,
        }
    }

    /// A translation was chosen: the pop-up closes and it downloads.
    pub fn choose_translation(&mut self, row: i32) {
        let place = usize::try_from(row)
            .ok()
            .and_then(|row| self.scripture.shown.get(row).copied());
        self.close_translation_dialog();
        let listing = place.and_then(|place| self.scripture.catalog.as_ref()?.get(place).cloned());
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

/// The places in `items` whose `words` (their names, abbreviation and
/// language) have every word of `search`, ignoring capitals, in order. An
/// empty search matches all.
pub(crate) fn matching<T>(items: &[T], search: &str, words: impl Fn(&T) -> String) -> Vec<usize> {
    let searched: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            let haystack = words(item).to_lowercase();
            searched.iter().all(|word| haystack.contains(word))
        })
        .map(|(place, _)| place)
        .collect()
}

/// A row's right side: the language and the abbreviation, such as
/// "English · BSB".
pub(crate) fn listing_detail(language: &str, abbreviation: &str) -> String {
    [language, abbreviation]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The computer's language, to list translations in it first. Unknown
/// when the system doesn't say: then the lists stay by name.
pub(crate) fn system_language() -> scripture::Language {
    sys_locale::get_locale().map_or_else(scripture::Language::default, |locale| {
        scripture::Language::from_tag(&locale)
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/scripture/catalog.rs"]
mod tests;
