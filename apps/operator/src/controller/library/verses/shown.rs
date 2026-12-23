//! What the Bible Verses dialog shows (ADR-0022): the translations under
//! their headings, the verses found or what is said instead, and the
//! verses chosen.

use crate::controller::Controller;
use crate::controller::library::verses::passage::reference;
use crate::controller::library::verses::translations::{Choice, OnlineList};
use crate::controller::media::scripture::catalog::listing_detail;
use crate::ui;
use scripture::{Bible, VerseAt};
use slint::{ComponentHandle, ModelRc, VecModel};

/// A translations row that isn't a translation.
fn label(kind: i32, name: &str) -> (Option<Choice>, ui::VerseTranslationRow) {
    (
        None,
        ui::VerseTranslationRow {
            kind,
            name: name.into(),
            ..Default::default()
        },
    )
}

const HEADING: i32 = 1;

const NOTE: i32 = 2;

impl Controller {
    /// The translations' rows, each with the translation it is: those
    /// downloaded, then YouVersion's when there is a key it accepts.
    pub(super) fn translation_rows(&self) -> Vec<(Option<Choice>, ui::VerseTranslationRow)> {
        let verses = &self.verses;
        let mut rows = vec![label(HEADING, "Downloaded")];
        let row = |choice: Choice, name: &str, detail: String| {
            (
                Some(choice),
                ui::VerseTranslationRow {
                    kind: 0,
                    name: name.into(),
                    detail: detail.into(),
                    chosen: verses.chosen == Some(choice),
                },
            )
        };
        let before = rows.len();
        for choice in &verses.shown {
            if let Choice::Downloaded(place) = *choice
                && let Some(translation) =
                    verses.translations.as_ref().and_then(|all| all.get(place))
            {
                let detail = listing_detail(&translation.language_name, &translation.short_name);
                rows.push(row(*choice, &translation.name, detail));
            }
        }
        if rows.len() == before {
            rows.push(label(
                NOTE,
                match &verses.translations {
                    None => "Loading…",
                    Some(all) if all.is_empty() => "None downloaded",
                    Some(_) => "Nothing found",
                },
            ));
        }
        let bibles = match &verses.online {
            OnlineList::Off => return rows,
            OnlineList::Loading => {
                rows.extend([label(HEADING, "YouVersion"), label(NOTE, "Loading…")]);
                return rows;
            }
            OnlineList::Unreachable => {
                rows.extend([
                    label(HEADING, "YouVersion"),
                    label(NOTE, "Can't reach YouVersion"),
                ]);
                return rows;
            }
            OnlineList::Listed(bibles) => bibles,
        };
        rows.push(label(HEADING, "YouVersion"));
        let before = rows.len();
        for choice in &verses.shown {
            if let Choice::YouVersion(place) = *choice
                && let Some(bible) = bibles.get(place)
            {
                let detail = listing_detail(&bible.language_tag, &bible.abbreviation);
                rows.push(row(*choice, bible.name(), detail));
            }
        }
        if rows.len() == before {
            rows.push(label(NOTE, "Nothing found"));
        }
        rows
    }

    /// Shows the translations, the verses found and what is chosen.
    pub(super) fn refresh_verses_dialog(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let dialog = ui.global::<ui::BibleVerses>();
        let verses = &self.verses;
        let translation_rows: Vec<ui::VerseTranslationRow> = self
            .translation_rows()
            .into_iter()
            .map(|(_, row)| row)
            .collect();
        dialog.set_translations(ModelRc::new(VecModel::from(translation_rows)));
        let chosen = verses
            .selection
            .map(|(anchor, end)| (anchor.min(end), anchor.max(end)));
        let bible = verses.bible.as_deref();
        let rows: Vec<ui::VerseRow> = bible
            .map(|bible| {
                verses
                    .found
                    .iter()
                    .enumerate()
                    .filter_map(|(row, at)| verse_row(bible, *at, verses.by_words, row, chosen))
                    .collect()
            })
            .unwrap_or_default();
        let online = verses.online_bible.as_ref();
        // A YouVersion chapter still on its way has no words yet.
        let waiting = online.is_some() && rows.iter().any(|row| row.text.is_empty());
        let unreachable = online.is_some_and(|online| online.unreachable);
        let typed = dialog.get_verse_search();
        let nothing_to_choose = verses.translations.as_ref().is_some_and(Vec::is_empty)
            && !matches!(verses.online, OnlineList::Loading | OnlineList::Listed(_));
        dialog.set_verses_message(
            if nothing_to_choose {
                "Download a translation in Settings → Media"
            } else if (bible.is_none() || waiting) && unreachable {
                "Can't reach YouVersion"
            } else if bible.is_none() || waiting {
                "Loading…"
            } else if rows.is_empty() && typed.trim().is_empty() {
                if online.is_some() {
                    "Type a reference"
                } else {
                    "Type a reference or words"
                }
            } else if rows.is_empty() && online.is_some() && verses.by_words {
                "Words need a downloaded translation"
            } else if rows.is_empty() {
                "Nothing found"
            } else {
                ""
            }
            .into(),
        );
        dialog.set_verses(ModelRc::new(VecModel::from(rows)));
        let chosen_text = bible
            .zip(chosen)
            .and_then(|(bible, (first, last))| {
                reference(bible, *verses.found.get(first)?, *verses.found.get(last)?)
            })
            .unwrap_or_default();
        dialog.set_chosen(chosen_text.into());
    }
}

/// A verse's row: "3:16", or with its book among words found.
fn verse_row(
    bible: &Bible,
    at: VerseAt,
    by_words: bool,
    row: usize,
    chosen: Option<(usize, usize)>,
) -> Option<ui::VerseRow> {
    let book = bible.books.get(at.book)?;
    let chapter = book.chapters.get(at.chapter)?;
    let verse = chapter.verses.get(at.verse)?;
    let place = format!("{}:{}", chapter.number, verse.number);
    Some(ui::VerseRow {
        reference: if by_words {
            format!("{} {place}", book.name)
        } else {
            place
        }
        .into(),
        text: verse.text.clone().into(),
        selected: chosen.is_some_and(|(first, last)| (first..=last).contains(&row)),
    })
}
