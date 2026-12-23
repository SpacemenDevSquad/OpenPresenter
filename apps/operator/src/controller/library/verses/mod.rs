//! Library + → Bible Verses… and File → Import to Library → Bible Verses…
//! (ADR-0022): verses chosen from a downloaded or YouVersion translation
//! become a library deck, with a theme and a category, like a text file.
//! The slides are filled on the drawing thread, which measures how the
//! text wraps in the slide's box.

pub(crate) mod dialog;
pub(crate) mod filling;
pub(crate) mod passage;
pub(crate) mod reading;
pub(crate) mod shown;
pub(crate) mod translations;

use crate::controller::Controller;
use crate::controller::library::dialogs::Pending;
use crate::controller::settings::deck_defaults::DEFAULT_LINES_PER_SLIDE;
use crate::controller::window::show_error;
use filling::{Piece, fill};
use model::{DeckInfo, Element, LibraryDeck, Slide, SlideSize, TextBox, TextSpan, Theme};
use passage::Passage;

/// The slide a passage's text goes on: a copy of `slide` with the text in
/// its element `text_box`, which holds at most `lines` lines.
#[derive(Debug, Clone)]
pub(crate) struct VerseSlide {
    slide: Slide,
    text_box: usize,
    lines: usize,
}

impl VerseSlide {
    /// `theme`'s slide with its import box, or without a theme the slide a
    /// text file's lyrics get, at `size`.
    pub(crate) fn new(theme: Option<&Theme>, size: SlideSize) -> Option<Self> {
        if let Some(theme) = theme {
            let (text_box, lines) = theme.import_box()?;
            return Some(Self {
                slide: theme.slide_with_text("")?,
                text_box,
                lines: lines as usize,
            });
        }
        let options = import_text::Options {
            size,
            lines_per_slide: DEFAULT_LINES_PER_SLIDE,
            title_slide: false,
        };
        let slide = import_text::read_pasted_text("x", "", &options)
            .slides
            .into_iter()
            .next()?;
        let text_box = slide
            .elements
            .iter()
            .position(|element| matches!(element, Element::Text(_)))?;
        Some(Self {
            slide,
            text_box,
            lines: DEFAULT_LINES_PER_SLIDE,
        })
    }

    /// The box with `text` and `spans` in it.
    fn text_box_with(&self, text: &str, spans: &[TextSpan]) -> Option<TextBox> {
        match self.slide.elements.get(self.text_box) {
            Some(Element::Text(text_box)) => Some(TextBox {
                text: text.to_owned(),
                spans: spans.to_vec(),
                ..text_box.clone()
            }),
            _ => None,
        }
    }

    /// The slide with `piece` in its box.
    pub(crate) fn with(&self, piece: &Piece) -> Slide {
        let mut slide = self.slide.clone();
        if let Some(text_box) = self.text_box_with(&piece.text, &piece.spans) {
            slide.elements[self.text_box] = Element::Text(text_box);
        }
        slide
    }

    /// The first verse alone on the slide, for the theme dialog's preview.
    pub(crate) fn first_verse(&self, passage: &Passage) -> Option<Slide> {
        let first = passage.verses.first()?;
        let piece = fill(std::slice::from_ref(first), |_, _| true);
        Some(self.with(piece.first()?))
    }
}

impl Controller {
    /// Imports `passage` as a library deck, after choosing a theme (when
    /// one can receive imported text) and a category.
    pub(crate) fn import_verses(&mut self, passage: Passage) {
        let themes = self.usable_themes();
        if themes.is_empty() {
            self.import_verses_with(passage, None);
            return;
        }
        let mut names = vec!["No theme".to_string()];
        names.extend(themes.iter().map(|theme| theme.name.clone()));
        let choice = self.last_theme(&themes).map_or(0, |index| index + 1);
        self.open_theme_dialog(
            "Import with a theme?",
            "The verses' slides take the chosen theme's look.",
            "",
            "Import",
            names,
            choice,
        );
        self.dialog = Some(Pending::ThemeForVerses(passage, themes));
        self.show_theme_preview(choice);
    }

    /// Fills the slides on the drawing thread, then asks for a category.
    pub(crate) fn import_verses_with(&mut self, passage: Passage, theme: Option<Theme>) {
        let defaults = self.deck_defaults();
        let size = theme
            .as_ref()
            .map_or(defaults.slide_size, |theme| theme.slide_size);
        let Some(layout) = VerseSlide::new(theme.as_ref(), size) else {
            show_error("Couldn't import the verses", "The theme has no import box.");
            return;
        };
        let transition = defaults.transition;
        self.previews.measure(move |renderer| {
            let pieces = fill(&passage.verses, |text, spans| {
                layout.text_box_with(text, spans).is_some_and(|text_box| {
                    renderer.text_geometry(&text_box).lines.len() <= layout.lines
                })
            });
            let deck = LibraryDeck {
                title: passage.title,
                category: None,
                slide_size: size,
                slides: pieces.iter().map(|piece| layout.with(piece)).collect(),
                transition,
                info: DeckInfo {
                    copyright: passage.notice,
                    ..DeckInfo::default()
                },
            };
            let _ = slint::invoke_from_event_loop(move || {
                crate::controller::with_controller(|controller| controller.verses_filled(deck));
            });
        });
    }

    fn verses_filled(&mut self, deck: LibraryDeck) {
        if deck.slides.is_empty() {
            show_error("Nothing to import", "There are no verses.");
        } else {
            self.ask_category_and_add(vec![deck]);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/library/verses.rs"]
mod tests;
