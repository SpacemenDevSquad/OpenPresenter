//! The Bible Verses dialog's translations (ADR-0022): those downloaded,
//! then, with a YouVersion key, YouVersion's, the computer's language
//! first. Both lists are read off the window thread. YouVersion's list is
//! kept for an hour, as long as YouVersion says it may be.

use crate::controller::Controller;
use crate::controller::media::scripture::catalog::{matching, system_language};
use crate::ui;
use scripture::{ScriptureError, Translation, YouVersionBible};
use slint::ComponentHandle;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Settings key: the translation last chosen, offered first next time.
/// A YouVersion one is "youversion-" and its number.
const LAST_TRANSLATION_SETTING: &str = "scripture.last_translation";

/// How long YouVersion's list is kept (its Cache-Control).
const YOUVERSION_LIST_KEPT: Duration = Duration::from_secs(60 * 60);

/// A translation in the dialog: a place in one of its two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    Downloaded(usize),
    YouVersion(usize),
}

/// Where YouVersion's list is.
#[derive(Debug, Clone, Default)]
pub(crate) enum OnlineList {
    /// No key, or one YouVersion refused: the section isn't shown.
    #[default]
    Off,
    Loading,
    /// YouVersion couldn't be reached.
    Unreachable,
    Listed(Arc<Vec<YouVersionBible>>),
}

/// YouVersion's list as last fetched, for the key it was fetched with.
#[derive(Debug, Clone)]
pub(crate) struct KeptList {
    pub(crate) key: String,
    pub(crate) fetched: Instant,
    pub(crate) bibles: Arc<Vec<YouVersionBible>>,
}

impl Controller {
    /// Library + → Bible Verses… or File → Import to Library → Bible
    /// Verses…: opens the dialog and reads which translations are
    /// downloaded and which YouVersion has.
    pub fn open_verses_dialog(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.verses = super::dialog::VersesDialog::default();
        let dialog = ui.global::<ui::BibleVerses>();
        dialog.set_translation_search("".into());
        dialog.set_verse_search("".into());
        dialog.set_open(true);
        self.list_youversion_bibles();
        self.refresh_verses_dialog();
        let spawned = std::thread::Builder::new()
            .name("verse-translations".into())
            .spawn(|| {
                let mut translations = database::scripture_folder()
                    .map(|folder| scripture::downloaded(&folder))
                    .unwrap_or_default();
                translations.sort_by_key(|translation| translation.name.to_lowercase());
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.verse_translations_read(translations);
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't read the translations");
            self.verse_translations_read(Vec::new());
        }
    }

    fn verse_translations_read(&mut self, translations: Vec<Translation>) {
        self.verses.translations = Some(translations);
        self.translation_lists_changed();
    }

    /// Lists YouVersion's translations with the key, unless there is none
    /// or the list from the last hour is still kept.
    fn list_youversion_bibles(&mut self) {
        let key = self.youversion_key();
        if key.is_empty() {
            self.verses.online = OnlineList::Off;
            return;
        }
        if let Some(kept) = &self.scripture.youversion_list
            && kept.key == key
            && kept.fetched.elapsed() < YOUVERSION_LIST_KEPT
        {
            self.verses.online = OnlineList::Listed(kept.bibles.clone());
            return;
        }
        self.verses.online = OnlineList::Loading;
        let spawned = std::thread::Builder::new()
            .name("youversion-list".into())
            .spawn(move || {
                let listed = scripture::fetch_youversion_bibles(&key).map(|mut bibles| {
                    scripture::language_first(&mut bibles, &system_language(), |bible| {
                        &bible.language_tag
                    });
                    bibles
                });
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.youversion_bibles_listed(key, listed);
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't list YouVersion's translations");
            self.verses.online = OnlineList::Unreachable;
        }
    }

    fn youversion_bibles_listed(
        &mut self,
        key: String,
        listed: Result<Vec<YouVersionBible>, ScriptureError>,
    ) {
        self.verses.online = match listed {
            Ok(bibles) => {
                let bibles = Arc::new(bibles);
                self.scripture.youversion_list = Some(KeptList {
                    key,
                    fetched: Instant::now(),
                    bibles: bibles.clone(),
                });
                OnlineList::Listed(bibles)
            }
            Err(ScriptureError::BadKey) => OnlineList::Off,
            Err(error) => {
                tracing::warn!(%error, "couldn't list YouVersion's translations");
                OnlineList::Unreachable
            }
        };
        self.translation_lists_changed();
    }

    /// One of the lists arrived: the search is applied again, and until
    /// one is chosen, the translation last used is chosen (or the first
    /// downloaded, else YouVersion's first) once it can be known.
    fn translation_lists_changed(&mut self) {
        let typed = self
            .ui
            .upgrade()
            .map(|ui| ui.global::<ui::BibleVerses>().get_translation_search())
            .unwrap_or_default();
        self.search_verse_translations(&typed);
        if self.verses.chosen.is_some() {
            return;
        }
        let Some(downloaded) = &self.verses.translations else {
            return;
        };
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_TRANSLATION_SETTING).ok().flatten())
            .unwrap_or_default();
        let online = match &self.verses.online {
            OnlineList::Listed(bibles) => bibles.as_slice(),
            _ => &[],
        };
        let last_downloaded = downloaded
            .iter()
            .position(|translation| translation.id == last);
        let last_online = online
            .iter()
            .position(|bible| format!("youversion-{}", bible.id) == last);
        let still_listing = matches!(self.verses.online, OnlineList::Loading);
        let choice = match (last_downloaded, last_online) {
            (Some(place), _) => Some(Choice::Downloaded(place)),
            (None, Some(place)) => Some(Choice::YouVersion(place)),
            // The last one may be YouVersion's: wait for its list.
            _ if still_listing && last.starts_with("youversion-") => None,
            _ if !downloaded.is_empty() => Some(Choice::Downloaded(0)),
            _ if !online.is_empty() => Some(Choice::YouVersion(0)),
            _ => None,
        };
        match choice {
            Some(choice) => self.choose_verse_translation_at(choice),
            None => self.refresh_verses_dialog(),
        }
    }

    /// The translations' search was typed in.
    pub fn search_verse_translations(&mut self, text: &str) {
        let downloaded = self.verses.translations.as_deref().unwrap_or_default();
        let mut shown: Vec<Choice> = matching(downloaded, text, |translation| {
            format!(
                "{} {} {} {}",
                translation.name,
                translation.english_name,
                translation.short_name,
                translation.language_name
            )
        })
        .into_iter()
        .map(Choice::Downloaded)
        .collect();
        if let OnlineList::Listed(bibles) = &self.verses.online {
            shown.extend(
                matching(bibles, text, |bible| {
                    format!(
                        "{} {} {} {}",
                        bible.name(),
                        bible.title,
                        bible.abbreviation,
                        bible.language_tag
                    )
                })
                .into_iter()
                .map(Choice::YouVersion),
            );
        }
        self.verses.shown = shown;
        self.refresh_verses_dialog();
    }

    /// Row `row` of the translations was clicked (headings and notes do
    /// nothing).
    pub fn choose_verse_translation(&mut self, row: i32) {
        let choice = usize::try_from(row).ok().and_then(|row| {
            self.translation_rows()
                .get(row)
                .and_then(|(choice, _)| *choice)
        });
        if let Some(choice) = choice {
            self.choose_verse_translation_at(choice);
        }
    }

    fn choose_verse_translation_at(&mut self, choice: Choice) {
        let id = match choice {
            Choice::Downloaded(place) => self
                .verses
                .translations
                .as_ref()
                .and_then(|translations| translations.get(place))
                .map(|translation| translation.id.clone()),
            Choice::YouVersion(place) => match &self.verses.online {
                OnlineList::Listed(bibles) => bibles
                    .get(place)
                    .map(|bible| format!("youversion-{}", bible.id)),
                _ => None,
            },
        };
        let Some(id) = id else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(LAST_TRANSLATION_SETTING, &id)
        {
            tracing::warn!(%error, "couldn't remember the translation");
        }
        let verses = &mut self.verses;
        verses.chosen = Some(choice);
        verses.bible = None;
        verses.index = None;
        verses.online_bible = None;
        verses.serial += 1;
        match choice {
            Choice::Downloaded(place) => self.read_downloaded_bible(place),
            Choice::YouVersion(place) => self.read_youversion_outline(place),
        }
    }
}
