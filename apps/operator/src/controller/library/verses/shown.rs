//! What the Bible Verses dialog shows (ADR-0022): the translations, the
//! verses found, the message said instead of either, and the verses
//! chosen.

use crate::controller::Controller;
use crate::controller::library::verses::passage::reference;
use crate::controller::media::scripture::catalog::listing_detail;
use crate::ui;
use scripture::{Bible, VerseAt};
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// Shows the translations, the verses found and what is chosen.
    pub(super) fn refresh_verses_dialog(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let dialog = ui.global::<ui::BibleVerses>();
        let verses = &self.verses;
        let translations = verses.translations.as_deref().unwrap_or_default();
        let translation_rows: Vec<ui::VerseTranslationRow> = verses
            .shown
            .iter()
            .filter_map(|&place| {
                let translation = translations.get(place)?;
                Some(ui::VerseTranslationRow {
                    name: translation.name.clone().into(),
                    detail: listing_detail(&translation.language_name, &translation.short_name)
                        .into(),
                    chosen: verses.chosen == Some(place),
                })
            })
            .collect();
        dialog.set_translations_message(
            match &verses.translations {
                None => "Loading…",
                Some(all) if all.is_empty() => "None downloaded",
                Some(_) if translation_rows.is_empty() => "Nothing found",
                Some(_) => "",
            }
            .into(),
        );
        dialog.set_translations(ModelRc::new(VecModel::from(translation_rows)));
        let chosen = verses
            .selection
            .map(|(anchor, end)| (anchor.min(end), anchor.max(end)));
        let bible = verses.bible.as_ref().map(|(bible, _)| bible.as_ref());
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
        let typed = dialog.get_verse_search();
        dialog.set_verses_message(
            if verses.translations.as_ref().is_some_and(Vec::is_empty) {
                "Download a translation in Settings → Media"
            } else if bible.is_none() {
                "Loading…"
            } else if rows.is_empty() && typed.trim().is_empty() {
                "Type a reference or words"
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
