use crate::controller::editor::typing::words::{char_floor, dragged_selection, line_at, word_at};

/// What a double-click on the `nth` character selects.
fn double_click(text: &str, nth: usize) -> &str {
    let offset = text
        .char_indices()
        .nth(nth)
        .map_or(text.len(), |(at, _)| at);
    &text[word_at(text, offset)]
}

#[test]
fn a_double_click_selects_the_word() {
    let text = "Amazing grace,  how sweet";
    for letter in 8..13 {
        assert_eq!(double_click(text, letter), "grace", "letter {letter}");
    }
    assert_eq!(double_click(text, 13), ",", "a sign is selected alone");
    assert_eq!(double_click(text, 14), "  ", "spaces together");
    assert_eq!(double_click(text, 7), " ", "not the word after it");
    assert_eq!(double_click("it’s here", 2), "it’s");
    assert_eq!(double_click("Cafe\u{301} no\u{308}el", 1), "Cafe\u{301}");
    assert_eq!(double_click("one\ntwo", 3), "", "the line break");
    assert_eq!(double_click("one\ntwo", 4), "two");
    assert_eq!(double_click("one", 99), "", "past the end");
    assert_eq!(double_click("", 0), "");
}

#[test]
fn dragging_keeps_what_the_press_selected() {
    // Pressed on "grace" (8..13) of "Amazing grace how sweet".
    let word = 8..13;
    assert_eq!(
        dragged_selection(&word, &(14..17)),
        (17, 8),
        "on to \"how\""
    );
    assert_eq!(
        dragged_selection(&word, &(0..7)),
        (0, 13),
        "back to \"Amazing\""
    );
    assert_eq!(
        dragged_selection(&word, &word),
        (13, 8),
        "on the word itself"
    );
    // From a caret, by letters.
    assert_eq!(dragged_selection(&(5..5), &(9..9)), (9, 5));
    assert_eq!(dragged_selection(&(5..5), &(2..2)), (2, 5));
}

#[test]
fn a_triple_click_selects_the_line() {
    let text = "Amazing grace\nhow sweet the sound\nThat saved";
    assert_eq!(&text[line_at(text, 20)], "how sweet the sound");
    assert_eq!(&text[line_at(text, 2)], "Amazing grace");
    assert_eq!(&text[line_at(text, text.len())], "That saved");
}

#[test]
fn offsets_stay_on_characters() {
    assert_eq!(char_floor("Café", 4), 3);
    assert_eq!(char_floor("Café", 99), 5);
}
