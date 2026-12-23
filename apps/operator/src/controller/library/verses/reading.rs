//! Reading the translation chosen in the Bible Verses dialog (ADR-0022),
//! off the window thread: a downloaded one's file with an index of its
//! words, or a YouVersion one's outline, whose chapters are fetched when
//! verses in them are listed. YouVersion's terms forbid keeping its text,
//! so chapters are kept only while the dialog is open; the outlines,
//! which hold no text, for the session.

use crate::controller::Controller;
use crate::controller::library::verses::translations::OnlineList;
use scripture::{Bible, ScriptureError, Verse, WordIndex, YouVersionOutline};
use std::collections::HashSet;
use std::sync::Arc;

/// The YouVersion translation chosen.
#[derive(Debug, Clone)]
pub(crate) struct OnlineBible {
    /// YouVersion's number for it.
    pub(crate) id: u32,
    pub(crate) key: String,
    /// Shown with its verses.
    pub(crate) copyright: String,
    /// Chapters (book and chapter places) fetched, or being fetched.
    pub(crate) asked: HashSet<(usize, usize)>,
    /// How many are on their way.
    pub(crate) waiting: usize,
    /// YouVersion couldn't be reached the last time.
    pub(crate) unreachable: bool,
}

impl Controller {
    /// Reads downloaded translation `place` and indexes its words.
    pub(super) fn read_downloaded_bible(&mut self, place: usize) {
        let serial = self.verses.serial;
        let file = self
            .verses
            .translations
            .as_ref()
            .and_then(|translations| translations.get(place))
            .zip(database::scripture_folder().ok())
            .and_then(|(translation, folder)| scripture::bible_file(&folder, &translation.id));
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
                        controller.downloaded_bible_read(serial, read);
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't read the translation");
        }
    }

    fn downloaded_bible_read(
        &mut self,
        serial: u64,
        read: Result<(Arc<Bible>, Arc<WordIndex>), String>,
    ) {
        if serial != self.verses.serial {
            return;
        }
        match read {
            Ok((bible, index)) => {
                self.verses.bible = Some(bible);
                self.verses.index = Some(index);
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't read the translation");
                crate::controller::window::show_error("Couldn't open the translation", &error);
            }
        }
        self.search_typed_verses();
    }

    /// Fetches YouVersion translation `place`'s outline, unless it was
    /// fetched earlier this session.
    pub(super) fn read_youversion_outline(&mut self, place: usize) {
        let OnlineList::Listed(bibles) = &self.verses.online else {
            return;
        };
        let Some(bible) = bibles.get(place).cloned() else {
            return;
        };
        let key = self.youversion_key();
        self.verses.online_bible = Some(OnlineBible {
            id: bible.id,
            key: key.clone(),
            copyright: String::new(),
            asked: HashSet::new(),
            waiting: 0,
            unreachable: false,
        });
        if let Some(outline) = self.scripture.youversion_outlines.get(&bible.id).cloned() {
            self.youversion_outline_read(self.verses.serial, Ok(outline));
            return;
        }
        let serial = self.verses.serial;
        self.refresh_verses_dialog();
        let spawned = std::thread::Builder::new()
            .name("youversion-outline".into())
            .spawn(move || {
                let read = scripture::fetch_youversion_outline(&key, &bible).map(Arc::new);
                let _ = slint::invoke_from_event_loop(move || {
                    crate::controller::with_controller(|controller| {
                        controller.youversion_outline_read(serial, read);
                    });
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't fetch the translation");
        }
    }

    fn youversion_outline_read(
        &mut self,
        serial: u64,
        read: Result<Arc<YouVersionOutline>, ScriptureError>,
    ) {
        if serial != self.verses.serial {
            return;
        }
        let Some(online) = &mut self.verses.online_bible else {
            return;
        };
        match read {
            Ok(outline) => {
                online.copyright = outline.copyright.clone();
                self.scripture
                    .youversion_outlines
                    .insert(online.id, outline.clone());
                self.verses.bible = Some(Arc::new(outline.bible.clone()));
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't fetch the translation");
                online.unreachable = true;
            }
        }
        self.search_typed_verses();
    }

    /// Fetches the chapters of the verses listed that haven't been yet.
    pub(super) fn fetch_listed_chapters(&mut self) {
        let verses = &mut self.verses;
        let (Some(online), Some(bible)) = (&mut verses.online_bible, &verses.bible) else {
            return;
        };
        let mut wanted: Vec<(usize, usize)> = verses
            .found
            .iter()
            .map(|at| (at.book, at.chapter))
            .filter(|chapter| !online.asked.contains(chapter))
            .collect();
        wanted.dedup();
        for (book_place, chapter_place) in wanted {
            let Some(book) = bible.books.get(book_place) else {
                continue;
            };
            let Some(chapter) = book.chapters.get(chapter_place) else {
                continue;
            };
            online.asked.insert((book_place, chapter_place));
            online.waiting += 1;
            online.unreachable = false;
            let (key, id, book_id, number) = (
                online.key.clone(),
                online.id,
                book.id.clone(),
                chapter.number,
            );
            let spawned = std::thread::Builder::new()
                .name("youversion-chapter".into())
                .spawn(move || {
                    let fetched = scripture::fetch_youversion_chapter(&key, id, &book_id, number);
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::controller::with_controller(|controller| {
                            controller.youversion_chapter_fetched(
                                id,
                                (book_place, chapter_place),
                                fetched,
                            );
                        });
                    });
                });
            if let Err(error) = spawned {
                tracing::warn!(%error, "couldn't fetch the chapter");
                online.waiting -= 1;
            }
        }
    }

    /// A chapter of YouVersion translation `bible_id` came back. It is used
    /// whatever was typed since, as the chapter counts as asked for.
    fn youversion_chapter_fetched(
        &mut self,
        bible_id: u32,
        (book, chapter): (usize, usize),
        fetched: Result<Vec<Verse>, ScriptureError>,
    ) {
        let verses = &mut self.verses;
        let Some(online) = verses
            .online_bible
            .as_mut()
            .filter(|online| online.id == bible_id)
        else {
            return;
        };
        online.waiting = online.waiting.saturating_sub(1);
        match fetched {
            Ok(fetched) => {
                if let Some(bible) = &mut verses.bible
                    && let Some(chapter) = Arc::make_mut(bible)
                        .books
                        .get_mut(book)
                        .and_then(|book| book.chapters.get_mut(chapter))
                {
                    fill_chapter(&mut chapter.verses, fetched);
                }
                // Verses that came with no words aren't listed.
                if let Some(bible) = &verses.bible {
                    let before = verses.found.len();
                    verses.found.retain(|at| {
                        (at.book, at.chapter) != (book, chapter)
                            || bible
                                .books
                                .get(at.book)
                                .and_then(|book| book.chapters.get(at.chapter))
                                .and_then(|chapter| chapter.verses.get(at.verse))
                                .is_some_and(|verse| !verse.text.is_empty())
                    });
                    if verses.found.len() != before {
                        verses.selection = None;
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't fetch the chapter");
                // Asked again at the next search.
                online.asked.remove(&(book, chapter));
                online.unreachable = true;
            }
        }
        self.refresh_verses_dialog();
    }
}

/// Puts a fetched chapter's words on the outline's verses, by number.
/// Verses the outline lacks are left out, since the verses listed point
/// at the outline's places; one with no words fetched stays empty.
pub(crate) fn fill_chapter(outline: &mut [Verse], fetched: Vec<Verse>) {
    for verse in fetched {
        if let Some(known) = outline
            .iter_mut()
            .find(|known| known.number == verse.number)
        {
            known.text = verse.text;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/library/verses/reading.rs"]
mod tests;
