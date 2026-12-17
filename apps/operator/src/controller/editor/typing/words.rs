//! Finding the word or line at a place in the text.

use std::ops::Range;

/// The selection (caret, and where it starts) of a drag from `origin` to
/// `unit`: everything from one to the other, both included.
pub(crate) fn dragged_selection(origin: &Range<usize>, unit: &Range<usize>) -> (usize, usize) {
    if unit.start < origin.start {
        (unit.start, origin.end)
    } else {
        (unit.end.max(origin.end), origin.start)
    }
}

/// `offset` moved back to the start of the character it is in, and no
/// further than the end of `text`.
pub(crate) fn char_floor(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// What a double-click on the character at byte `offset` selects: its word
/// (letters, digits, accents and apostrophes), or the spaces or the single
/// sign there. Nothing at a line break or the end of the text.
pub(crate) fn word_at(text: &str, offset: usize) -> Range<usize> {
    let offset = char_floor(text, offset);
    let Some(clicked) = text[offset..].chars().next().filter(|c| *c != '\n') else {
        return offset..offset;
    };
    let is_word = |c: char| {
        // Accents written as characters of their own belong to their letter.
        c.is_alphanumeric() || matches!(c, '\'' | '’' | '\u{300}'..='\u{36F}')
    };
    let is_space = |c: char| c.is_whitespace() && c != '\n';
    let same: &dyn Fn(char) -> bool = if is_word(clicked) {
        &is_word
    } else if is_space(clicked) {
        &is_space
    } else {
        return offset..offset + clicked.len_utf8();
    };
    let before = text[..offset].trim_end_matches(same).len();
    let after = text[offset..].trim_start_matches(same).len();
    before..text.len() - after
}

/// The line around byte `offset`: the text between the line breaks before
/// and after it.
pub(crate) fn line_at(text: &str, offset: usize) -> Range<usize> {
    let offset = char_floor(text, offset);
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |index| offset + index);
    start..end
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/editor/typing/words.rs"]
mod tests;
