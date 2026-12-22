//! YouVersion Platform translations (ADR-0022): the key in Settings →
//! Media, listing what it can use, and adding one. They are internet only:
//! YouVersion's terms forbid keeping whole Bibles, so only which were added
//! is kept, in the library's settings.

use crate::controller::Controller;
use crate::controller::media::scripture::catalog::{Shown, listing_detail, matching};
use crate::ui;
use scripture::{ScriptureError, YouVersionBible};

/// Settings key: the YouVersion API key, as typed; empty for none.
const YOUVERSION_KEY_SETTING: &str = "scripture.youversion_key";

/// Settings key: the YouVersion translations added, as JSON.
const YOUVERSION_ADDED_SETTING: &str = "scripture.youversion_bibles";

/// Where people get a key.
pub(crate) const YOUVERSION_KEY_PAGE: &str = "https://platform.youversion.com/platform/apps";

impl Controller {
    /// The YouVersion API key, or empty.
    pub(crate) fn youversion_key(&self) -> String {
        self.database()
            .and_then(|database| database.setting(YOUVERSION_KEY_SETTING).ok().flatten())
            .unwrap_or_default()
    }

    /// The YouVersion API key field was left or Enter was pressed in it.
    /// Spaces around it are dropped; empty removes it.
    pub fn set_youversion_key_text(&mut self, text: &str) {
        let key = text.trim();
        if key != self.youversion_key() {
            self.save_setting(YOUVERSION_KEY_SETTING, key);
            self.scripture.youversion_error = None;
        }
        self.show_scripture_settings();
    }

    /// Settings → Media → Get a Key…: YouVersion's page for making one.
    pub fn open_youversion_key_page(&mut self) {
        self.open_web_link(YOUVERSION_KEY_PAGE);
    }

    /// The YouVersion translations added, in the order they were.
    pub(crate) fn youversion_added(&self) -> Vec<YouVersionBible> {
        let Some(json) = self
            .database()
            .and_then(|database| database.setting(YOUVERSION_ADDED_SETTING).ok().flatten())
        else {
            return Vec::new();
        };
        scripture::added_from_text(&json).unwrap_or_else(|error| {
            tracing::warn!(%error, "the added YouVersion translations are unreadable");
            Vec::new()
        })
    }

    /// Lists what the key can use, unless that is known, has failed, or
    /// there is no key.
    pub(crate) fn fetch_youversion_if_needed(&mut self) {
        let key = self.youversion_key();
        let scripture = &mut self.scripture;
        let listed = matches!(&scripture.youversion, Some((listed_with, _)) if *listed_with == key);
        if key.is_empty() || listed || scripture.youversion_fetching {
            return;
        }
        if scripture.youversion_error.is_some() {
            return;
        }
        scripture.youversion_fetching = true;
        let asked_with = key.clone();
        let spawned = std::thread::Builder::new()
            .name("youversion-list".into())
            .spawn(move || {
                let result = scripture::fetch_youversion_bibles(&key);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.youversion_fetched(key, result);
                    });
                });
            });
        if let Err(error) = spawned {
            self.youversion_fetched(
                asked_with,
                Err(ScriptureError::YouVersion(error.to_string())),
            );
        }
    }

    /// YouVersion's list came back, or couldn't be fetched (said in the
    /// pop-up).
    fn youversion_fetched(
        &mut self,
        key: String,
        result: Result<Vec<YouVersionBible>, ScriptureError>,
    ) {
        self.scripture.youversion_fetching = false;
        match result {
            Ok(bibles) => self.scripture.youversion = Some((key, bibles)),
            Err(error) => {
                tracing::warn!(%error, "couldn't list the YouVersion translations");
                self.scripture.youversion_error = Some(youversion_message(&error));
            }
        }
        self.refresh_translations();
    }

    /// YouVersion's translations matching `search`, marking those added;
    /// or why there are none to show.
    pub(crate) fn youversion_shown(&self, search: &str) -> Shown {
        let say = |message: &str| Shown {
            loading: false,
            message: message.to_string(),
            places: Vec::new(),
            rows: Vec::new(),
        };
        let key = self.youversion_key();
        if key.is_empty() {
            return say(NO_KEY);
        }
        if let Some(error) = &self.scripture.youversion_error {
            return say(error);
        }
        let bibles = match &self.scripture.youversion {
            Some((listed_with, bibles)) if *listed_with == key => bibles,
            _ => {
                let mut waiting = say("");
                waiting.loading = true;
                return waiting;
            }
        };
        let places = matching(bibles, search, |bible| {
            [
                bible.name(),
                &bible.title,
                &bible.abbreviation,
                &bible.language_tag,
            ]
            .join(" ")
        });
        let added: Vec<u32> = self
            .youversion_added()
            .iter()
            .map(|bible| bible.id)
            .collect();
        let rows = places
            .iter()
            .map(|&place| {
                let bible = &bibles[place];
                ui::TranslationRow {
                    name: bible.name().into(),
                    detail: listing_detail(&bible.language_tag, &bible.abbreviation).into(),
                    downloaded: added.contains(&bible.id),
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

    /// Adds the YouVersion translation at `place` in the list, once.
    pub(crate) fn add_youversion(&mut self, place: usize) {
        let Some(bible) = self
            .scripture
            .youversion
            .as_ref()
            .and_then(|(_, bibles)| bibles.get(place))
            .cloned()
        else {
            return;
        };
        let mut added = self.youversion_added();
        if added.iter().any(|known| known.id == bible.id) {
            return;
        }
        tracing::info!(id = bible.id, "added a YouVersion translation");
        added.push(bible);
        self.save_setting(YOUVERSION_ADDED_SETTING, &scripture::added_to_text(&added));
    }
}

/// Said in the pop-up when there is no key.
pub(crate) const NO_KEY: &str = "No YouVersion API key.\nAdd one in Settings → Media.";

/// Said in the pop-up when YouVersion's list couldn't be fetched.
pub(crate) fn youversion_message(error: &ScriptureError) -> String {
    match error {
        ScriptureError::BadKey => {
            "The YouVersion API key isn't valid.\nCheck it in Settings → Media.".to_string()
        }
        other => format!("Couldn't get the list: {other}"),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/media/scripture/youversion.rs"]
mod tests;
