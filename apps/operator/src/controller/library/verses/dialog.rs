//! The Bible Verses dialog (ADR-0022): a translation chosen
//! ([`translations`](super::translations)), then a reference or words
//! typed, and the verses found, from which a run is chosen. A reference is
//! looked up at once, as it takes about a microsecond; words are searched
//! off the window thread, in downloaded translations only.

use crate::controller::Controller;
use crate::controller::library::verses::passage::{passage, select, with_words};
use crate::controller::library::verses::reading::OnlineBible;
use crate::controller::library::verses::translations::{Choice, OnlineList};
use crate::ui;
use scripture::{Bible, Translation, VerseAt, WordIndex};
use slint::ComponentHandle;
use std::sync::Arc;

/// At most this many verses are found by their words.
const MOST_FOUND: usize = 500;

/// What the dialog knows while it is open.
#[derive(Debug, Default)]
pub(crate) struct VersesDialog {
    /// The translations downloaded, by name; `None` while being read.
    pub(super) translations: Option<Vec<Translation>>,
    /// YouVersion's translations.
    pub(super) online: OnlineList,
    /// The translations that match the search, downloaded first.
    pub(super) shown: Vec<Choice>,
    /// The translation chosen, and its verses once read: a downloaded
    /// one's with an index of its words, or a YouVersion one's outline,
    /// filled in as chapters are fetched.
    pub(super) chosen: Option<Choice>,
    pub(super) bible: Option<Arc<Bible>>,
    pub(super) index: Option<Arc<WordIndex>>,
    pub(super) online_bible: Option<OnlineBible>,
    /// The book last shown, for "3:16" and "3".
    pub(super) book: Option<String>,
    /// The verses listed, and whether they were found by their words.
    pub(super) found: Vec<VerseAt>,
    pub(super) by_words: bool,
    /// The run of `found` chosen: the row first clicked and the last.
    pub(super) selection: Option<(usize, usize)>,
    /// Counts translations chosen and searches, so only the newest one's
    /// answer is used.
    pub(super) serial: u64,
}

impl Controller {
    /// Searches again for what is typed, now that the translation is
    /// read.
    pub(super) fn search_typed_verses(&mut self) {
        let typed: String = self
            .ui
            .upgrade()
            .map(|ui| ui.global::<ui::BibleVerses>().get_verse_search().into())
            .unwrap_or_default();
        self.search_verses(&typed);
    }

    /// The verses' search was typed in: a reference is looked up, and
    /// anything else is searched as words. Online, a whole book shows its
    /// first chapter, as YouVersion gives one chapter at a time.
    pub fn search_verses(&mut self, text: &str) {
        let verses = &mut self.verses;
        verses.serial += 1;
        verses.selection = None;
        verses.found.clear();
        let Some(bible) = verses.bible.clone() else {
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
            let mut typed = typed.in_book(&current);
            if verses.online_bible.is_some() && typed.chapter.is_none() {
                typed.chapter = Some(1);
            }
            verses.book = typed.book.clone();
            let found = scripture::look_up(&bible, &typed);
            // A YouVersion outline's verses get their words later.
            verses.found = if verses.online_bible.is_some() {
                found
            } else {
                with_words(&bible, found)
            };
            verses.by_words = false;
            self.fetch_listed_chapters();
            self.refresh_verses_dialog();
            return;
        }
        let serial = verses.serial;
        verses.by_words = true;
        let index = verses.index.clone();
        self.refresh_verses_dialog();
        let Some(index) = index.filter(|_| !text.trim().is_empty()) else {
            return;
        };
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
            let Some(bible) = verses.bible.clone() else {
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
    /// A YouVersion translation's copyright goes with them.
    pub fn import_chosen_verses(&mut self) {
        let chosen = self.chosen_verses();
        let Some(bible) = self.verses.bible.clone() else {
            return;
        };
        let Some(mut found) = passage(&bible, &chosen) else {
            return;
        };
        if let Some(online) = &self.verses.online_bible
            && !online.copyright.is_empty()
        {
            found.notice = format!("{}. {}", found.notice, online.copyright);
        }
        self.close_verses_dialog();
        self.import_verses(found);
    }

    /// Cancel, or the dialog is done with: it closes and lets the
    /// translation, and any text fetched from YouVersion, go.
    pub fn close_verses_dialog(&mut self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::BibleVerses>().set_open(false);
        }
        self.verses = VersesDialog::default();
    }
}
