//! The text and its styling from the RTF that ProPresenter stores in each
//! text box.
//!
//! This is a small reader of the parts of RTF that macOS's and Windows'
//! text systems write, not a full RTF parser. It keeps the words, line
//! breaks, and for each piece of text its font, size, color, bold, italic,
//! underline, strikethrough and capitals, plus the paragraph alignment.
//! Unknown control words are ignored; the style tables are read for fonts
//! and colors, and other tables are skipped.

pub(crate) mod document;
pub(crate) mod reader;

use crate::rtf::document::Document;
use crate::rtf::reader::{Format, Reader};

/// Just the text of an RTF document (see [`Document::text`]).
#[cfg(test)]
pub fn to_text(rtf: &[u8]) -> String {
    parse(rtf).text
}

/// Reads an RTF document.
pub fn parse(rtf: &[u8]) -> Document {
    let source = String::from_utf8_lossy(rtf);
    let mut reader = Reader::default();
    reader.read(&source);
    reader.finish()
}

/// Trailing spaces off each line, blank lines off both ends.
fn tidy(chars: Vec<(char, Format)>) -> Vec<(char, Format)> {
    let mut lines: Vec<Vec<(char, Format)>> = vec![Vec::new()];
    for (c, format) in chars {
        if c == '\n' {
            lines.push(Vec::new());
        } else if let Some(line) = lines.last_mut() {
            line.push((c, format));
        }
    }
    for line in &mut lines {
        while line.last().is_some_and(|(c, _)| c.is_whitespace()) {
            line.pop();
        }
    }
    let blank = |line: &Vec<(char, Format)>| line.iter().all(|(c, _)| c.is_whitespace());
    let (Some(first), Some(last)) = (
        lines.iter().position(|line| !blank(line)),
        lines.iter().rposition(|line| !blank(line)),
    ) else {
        return Vec::new();
    };
    let mut tidied = Vec::new();
    for (index, line) in lines[first..=last].iter().enumerate() {
        if index > 0 {
            let format = tidied
                .last()
                .map_or_else(Format::default, |(_, format)| *format);
            tidied.push(('\n', format));
        }
        tidied.extend_from_slice(line);
    }
    tidied
}

#[cfg(test)]
#[path = "../../tests/unit/rtf.rs"]
mod tests;
