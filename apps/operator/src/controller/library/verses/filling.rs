//! Filling slides with verses the way lyrics fill them (ADR-0022): verses
//! run together, each with its number raised, until the box holds as many
//! lines as it may. A verse that doesn't fit starts the next slide; one too
//! long for a slide of its own is split between words.

use model::{TextRaise, TextSpan};

/// One verse to put on slides: its number as shown ("16", or "4:1" where a
/// chapter starts), and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PassageVerse {
    pub(crate) number: String,
    pub(crate) text: String,
}

/// A slide's text and its raised verse numbers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) text: String,
    pub(crate) spans: Vec<TextSpan>,
    /// The last thing added was a verse number: the next word follows it
    /// without a space.
    after_number: bool,
}

impl Piece {
    fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    fn with_number(&self, number: &str) -> Self {
        let mut piece = self.clone();
        if !piece.text.is_empty() {
            piece.text.push(' ');
        }
        let start = piece.text.len();
        piece.text.push_str(number);
        piece.spans.push(TextSpan {
            start,
            end: piece.text.len(),
            raise: Some(TextRaise::Raised),
            ..TextSpan::default()
        });
        piece.after_number = true;
        piece
    }

    fn with_words(&self, words: &str) -> Self {
        let mut piece = self.clone();
        if !piece.text.is_empty() && !piece.after_number {
            piece.text.push(' ');
        }
        piece.text.push_str(words);
        piece.after_number = false;
        piece
    }
}

/// The slides' text for `verses`. `fits` says whether a text, with its
/// spans, fits in the slide's box.
pub(crate) fn fill(
    verses: &[PassageVerse],
    mut fits: impl FnMut(&str, &[TextSpan]) -> bool,
) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut current = Piece::default();
    let mut fits = |piece: &Piece| fits(&piece.text, &piece.spans);
    for verse in verses {
        let text = verse.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let joined = current.with_number(&verse.number).with_words(&text);
        if fits(&joined) {
            current = joined;
            continue;
        }
        if !current.is_empty() {
            pieces.push(std::mem::take(&mut current));
        }
        let alone = Piece::default()
            .with_number(&verse.number)
            .with_words(&text);
        if fits(&alone) {
            current = alone;
            continue;
        }
        // Too long for one slide: as many words as fit on each.
        current = Piece::default().with_number(&verse.number);
        for word in text.split(' ') {
            let longer = current.with_words(word);
            if fits(&longer) || current.is_empty() || current.after_number {
                current = longer;
            } else {
                pieces.push(std::mem::take(&mut current));
                current = Piece::default().with_words(word);
            }
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/library/verses/filling.rs"]
mod tests;
