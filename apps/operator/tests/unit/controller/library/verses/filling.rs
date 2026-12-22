use crate::controller::library::verses::filling::{PassageVerse, fill};
use model::TextRaise;

fn verse(number: &str, text: &str) -> PassageVerse {
    PassageVerse {
        number: number.into(),
        text: text.into(),
    }
}

/// A box that holds `most` characters.
fn holds(most: usize) -> impl FnMut(&str, &[model::TextSpan]) -> bool {
    move |text, _| text.chars().count() <= most
}

fn texts(pieces: &[crate::controller::library::verses::filling::Piece]) -> Vec<&str> {
    pieces.iter().map(|piece| piece.text.as_str()).collect()
}

#[test]
fn verses_run_together_until_the_box_is_full() {
    let verses = [
        verse("1", "In the start."),
        verse("2", "A lamp."),
        verse("3", "Warm room."),
    ];
    let pieces = fill(&verses, holds(25));
    assert_eq!(texts(&pieces), ["1In the start. 2A lamp.", "3Warm room."]);
}

#[test]
fn verse_numbers_are_raised_and_nothing_else_is() {
    let pieces = fill(
        &[verse("16", "A river."), verse("4:1", "A day.")],
        holds(100),
    );
    let piece = &pieces[0];
    let raised: Vec<&str> = piece
        .spans
        .iter()
        .map(|span| {
            assert_eq!(span.raise, Some(TextRaise::Raised));
            &piece.text[span.start..span.end]
        })
        .collect();
    assert_eq!(raised, ["16", "4:1"]);
}

#[test]
fn a_verse_too_long_for_one_slide_is_split_between_words() {
    let pieces = fill(&[verse("1", "one two three four five")], holds(10));
    assert_eq!(texts(&pieces), ["1one two", "three four", "five"]);
    assert_eq!(pieces[1].spans, []);
}

#[test]
fn a_word_longer_than_the_box_still_gets_a_slide() {
    let pieces = fill(&[verse("1", "a enormousword b")], holds(4));
    assert_eq!(texts(&pieces), ["1a", "enormousword", "b"]);
}

#[test]
fn nothing_makes_no_slides() {
    assert!(fill(&[], holds(10)).is_empty());
}
