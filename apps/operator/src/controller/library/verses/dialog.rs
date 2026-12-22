//! The Bible Verses dialog (ADR-0022): the translations downloaded, then
//! a reference or words typed, and the verses found, from which a run is
//! chosen. Files are read and words searched off the window thread; a
//! reference is looked up at once, as it takes about a microsecond.

use crate::controller::Controller;
use crate::controller::library::verses::passage::{passage, select};
use crate::controller::media::scripture::catalog::matching;
use crate::ui;
use scripture::{Bible, Translation, VerseAt, WordIndex};
use slint::ComponentHandle;
use std::sync::Arc;

/// Settings key: the translation last chosen, offered first next time.
const LAST_TRANSLATION_SETTING: &str = "scripture.last_translation";

/// At most this many verses are found by their words.
const MOST_FOUND: usize = 500;

/// What the dialog knows while it is open.
#[derive(Debug, Default)]
pub(crate) struct VersesDialog {
    /// The translations downloaded, by name; `None` while being read.
    pub(super) translations: Option<Vec<Translation>>,
    /// The places in `translations` that match the search.
    pub(super) shown: Vec<usize>,
    /// The translation chosen, and its verses once read.
    pub(super) chosen: Option<usize>,
    pub(super) bible: Option<(Arc<Bible>, Arc<WordIndex>)>,
    /// The book last shown, for "3:16" and "3".
    pub(super) book: Option<String>,
    /// The verses listed, and whether they were found by their words.
    pub(super) found: Vec<VerseAt>,
    pub(super) by_words: bool,
    /// The run of `found` chosen: the row first clicked and the last.
    pub(super) selection: Option<(usize, usize)>,
    /// Counts reads and searches, so only the newest one's answer is
    /// used.
    pub(super) serial: u64,
}

impl Controller {
    /// Library + → Bible Verses… or File → Import to Library → Bible
    /// Verses…: opens the dialog and reads which translations are
    /// downloaded.
    pub fn open_verses_dialog(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        self.verses = VersesDialog::default();
        let dialog = ui.global::<ui::BibleVerses>();
        dialog.set_translation_search("".into());
        dialog.set_verse_search("".into());
        dialog.set_open(true);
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
        let last = self
            .database()
            .and_then(|database| database.setting(LAST_TRANSLATION_SETTING).ok().flatten());
        let first = last
            .and_then(|id| {
                translations
                    .iter()
                    .position(|translation| translation.id == id)
            })
            .or((!translations.is_empty()).then_some(0));
        self.verses.shown = (0..translations.len()).collect();
        self.verses.translations = Some(translations);
        match first {
            Some(place) => self.choose_verse_translation_at(place),
            None => self.refresh_verses_dialog(),
        }
    }

    /// The translations' search was typed in.
    pub fn search_verse_translations(&mut self, text: &str) {
        let translations = self.verses.translations.as_deref().unwrap_or_default();
        self.verses.shown = matching(translations, text, |translation| {
            format!(
                "{} {} {} {}",
                translation.name,
                translation.english_name,
                translation.short_name,
                translation.language_name
            )
        });
        self.refresh_verses_dialog();
    }

    /// Row `row` of the translations was clicked.
    pub fn choose_verse_translation(&mut self, row: i32) {
        let place = usize::try_from(row)
            .ok()
            .and_then(|row| self.verses.shown.get(row).copied());
        if let Some(place) = place {
            self.choose_verse_translation_at(place);
        }
    }

    fn choose_verse_translation_at(&mut self, place: usize) {
        let Some(translation) = self
            .verses
            .translations
            .as_ref()
            .and_then(|translations| translations.get(place))
        else {
            return;
        };
        if let Some(database) = self.database()
            && let Err(error) = database.set_setting(LAST_TRANSLATION_SETTING, &translation.id)
        {
            tracing::warn!(%error, "couldn't remember the translation");
        }
        let file = database::scripture_folder()
            .ok()
            .and_then(|folder| scripture::bible_file(&folder, &translation.id));
        let verses = &mut self.verses;
        verses.chosen = Some(place);
        verses.bible = None;
        verses.serial += 1;
        let serial = verses.serial;
        self.refresh_verses_dialog();
        let Some(file) = file else {
            return;
        };
        let spawned = std::thread::Builder::new()
            .name("verse-bible".into())
            .spawn(move || {
                let read = scripture::read_bible(&file)
                    .map(|bible| {
                        let index = WordIndex::new(&bible);
                        (Arc::new(bible), Arc::new(index))
                    })
                    .map_err(|error| error.to_string());
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.verse_bible_read(serial, read);
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't read the translation");
        }
    }

    fn verse_bible_read(
        &mut self,
        serial: u64,
        read: Result<(Arc<Bible>, Arc<WordIndex>), String>,
    ) {
        if serial != self.verses.serial {
            return;
        }
        match read {
            Ok(bible) => self.verses.bible = Some(bible),
            Err(error) => {
                tracing::warn!(%error, "couldn't read the translation");
                crate::controller::window::show_error("Couldn't open the translation", &error);
            }
        }
        let typed = self.verse_search_text();
        self.search_verses(&typed);
    }

    fn verse_search_text(&self) -> String {
        self.ui
            .upgrade()
            .map(|ui| ui.global::<ui::BibleVerses>().get_verse_search().into())
            .unwrap_or_default()
    }

    /// The verses' search was typed in: a reference is looked up, and
    /// anything else is searched as words.
    pub fn search_verses(&mut self, text: &str) {
        let verses = &mut self.verses;
        verses.serial += 1;
        verses.selection = None;
        verses.found.clear();
        let Some((bible, index)) = verses.bible.clone() else {
            self.refresh_verses_dialog();
            return;
        };
        let own_names: Vec<(&str, &str)> = bible
            .books
            .iter()
            .map(|book| (book.id.as_str(), book.name.as_str()))
            .collect();
        if let Some(typed) = scripture::parse_reference(text, &own_names) {
            let current = verses
                .book
                .clone()
                .or_else(|| bible.books.first().map(|book| book.id.clone()))
                .unwrap_or_default();
            let typed = typed.in_book(&current);
            verses.book = typed.book.clone();
            verses.found = scripture::look_up(&bible, &typed);
            verses.by_words = false;
            self.refresh_verses_dialog();
            return;
        }
        let serial = verses.serial;
        self.refresh_verses_dialog();
        if text.trim().is_empty() {
            return;
        }
        let words = text.to_owned();
        let spawned = std::thread::Builder::new()
            .name("verse-search".into())
            .spawn(move || {
                let found = index.search(&words, MOST_FOUND);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.verse_words_found(serial, found);
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't search the verses");
        }
    }

    fn verse_words_found(&mut self, serial: u64, found: Vec<VerseAt>) {
        if serial == self.verses.serial {
            self.verses.found = found;
            self.verses.by_words = true;
            self.refresh_verses_dialog();
        }
    }

    /// Verse row `row` was clicked, with Shift if `extend`. Among words
    /// found, a click shows the verse's chapter with the verse chosen.
    pub fn click_verse(&mut self, row: i32, extend: bool) {
        let Some(row) = usize::try_from(row).ok() else {
            return;
        };
        let verses = &mut self.verses;
        let Some(&at) = verses.found.get(row) else {
            return;
        };
        if verses.by_words {
            let Some((bible, _)) = verses.bible.clone() else {
                return;
            };
            let Some(book) = bible.books.get(at.book) else {
                return;
            };
            let number = book
                .chapters
                .get(at.chapter)
                .map_or(0, |chapter| chapter.number);
            let typed = format!("{} {number}", book.name);
            verses.book = Some(book.id.clone());
            if let Some(ui) = self.ui.upgrade() {
                ui.global::<ui::BibleVerses>()
                    .set_verse_search(typed.clone().into());
            }
            self.search_verses(&typed);
            let place = self.verses.found.iter().position(|found| *found == at);
            self.verses.selection = place.map(|place| (place, place));
        } else {
            verses.selection = Some(select(verses.selection, row, extend));
        }
        self.refresh_verses_dialog();
    }

    /// The verses chosen, in order.
    fn chosen_verses(&self) -> Vec<VerseAt> {
        let Some((anchor, end)) = self.verses.selection else {
            return Vec::new();
        };
        let (first, last) = (anchor.min(end), anchor.max(end));
        self.verses
            .found
            .get(first..=last)
            .unwrap_or_default()
            .to_vec()
    }

    /// Import… was clicked: the dialog closes and the verses are imported.
    pub fn import_chosen_verses(&mut self) {
        let chosen = self.chosen_verses();
        let Some((bible, _)) = self.verses.bible.clone() else {
            return;
        };
        let Some(found) = passage(&bible, &chosen) else {
            return;
        };
        self.close_verses_dialog();
        self.import_verses(found);
    }

    /// Cancel, or the dialog is done with: it closes and lets the
    /// translation go.
    pub fn close_verses_dialog(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::BibleVerses>().set_open(false);
        }
        self.verses = VersesDialog::default();
    }
}
