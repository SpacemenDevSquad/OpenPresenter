//! Plain text from the RTF that ProPresenter stores in each text box.
//!
//! Only the words and line breaks are kept; fonts, sizes and colors are not
//! imported (Phase 6 imports text, not styling). This is a small reader of
//! the parts of RTF that macOS's and Windows' text systems write, not a full
//! RTF parser: unknown control words are ignored, and the font, color and
//! style tables are skipped.

/// The text of an RTF document, with paragraphs and line breaks as `\n`.
/// Trailing spaces are removed from each line, and blank lines from the
/// start and end.
pub fn to_text(rtf: &[u8]) -> String {
    let source = String::from_utf8_lossy(rtf);
    let mut chars = source.chars().peekable();
    let mut text = String::new();
    // One entry per open `{` group: whether its text is skipped, and how
    // many fallback characters follow a `\uN` (`\ucN`).
    let mut groups: Vec<Group> = vec![Group::default()];
    // Fallback characters still to skip after a `\uN`.
    let mut fallback_to_skip = 0u32;

    while let Some(c) = chars.next() {
        let group = groups.last().copied().unwrap_or_default();
        match c {
            '{' => groups.push(group),
            '}' => {
                if groups.len() > 1 {
                    groups.pop();
                }
            }
            '\\' => match chars.peek().copied() {
                Some(letter) if letter.is_ascii_alphabetic() => {
                    let mut word = String::new();
                    while let Some(&next) = chars.peek().filter(|next| next.is_ascii_alphabetic()) {
                        word.push(next);
                        chars.next();
                    }
                    let mut digits = String::new();
                    if chars.peek() == Some(&'-') {
                        digits.push('-');
                        chars.next();
                    }
                    while let Some(&next) = chars.peek().filter(|next| next.is_ascii_digit()) {
                        digits.push(next);
                        chars.next();
                    }
                    let parameter = digits.parse::<i32>().ok();
                    // One space after a control word only ends it.
                    if chars.peek() == Some(&' ') {
                        chars.next();
                    }
                    let current = groups.last_mut().expect("the outer group is never popped");
                    if SKIPPED_DESTINATIONS.contains(&word.as_str()) {
                        current.skip = true;
                        continue;
                    }
                    if word == "uc" {
                        current.fallback_length = parameter.unwrap_or(1).max(0).unsigned_abs();
                        continue;
                    }
                    if current.skip {
                        continue;
                    }
                    if word == "u" {
                        if let Some(code) = parameter {
                            // Codes above 32767 are written as negative numbers.
                            let code = if code < 0 { code + 65_536 } else { code };
                            push_char(&mut text, char::from_u32(code.unsigned_abs()));
                        }
                        fallback_to_skip = current.fallback_length;
                        continue;
                    }
                    fallback_to_skip = 0;
                    match word.as_str() {
                        "par" | "line" | "row" => text.push('\n'),
                        "tab" | "cell" => text.push('\t'),
                        "emdash" => text.push('—'),
                        "endash" => text.push('–'),
                        "bullet" => text.push('•'),
                        "lquote" => text.push('‘'),
                        "rquote" => text.push('’'),
                        "ldblquote" => text.push('“'),
                        "rdblquote" => text.push('”'),
                        _ => {}
                    }
                }
                Some('\'') => {
                    chars.next();
                    let high = chars.next().and_then(|c| c.to_digit(16));
                    let low = chars.next().and_then(|c| c.to_digit(16));
                    if fallback_to_skip > 0 {
                        fallback_to_skip -= 1;
                        continue;
                    }
                    if let (Some(high), Some(low), false) = (high, low, group.skip) {
                        // Both digits are below 16, so this fits in a byte.
                        text.push(windows_1252((high * 16 + low) as u8));
                    }
                }
                Some(escaped) => {
                    chars.next();
                    if group.skip {
                        continue;
                    }
                    match escaped {
                        '*' => {
                            if let Some(current) = groups.last_mut() {
                                current.skip = true;
                            }
                        }
                        // A backslash before a line break is a paragraph
                        // (macOS writes line breaks this way).
                        '\n' | '\r' => text.push('\n'),
                        '{' | '}' | '\\' => push_text(&mut text, escaped, &mut fallback_to_skip),
                        '~' => text.push('\u{a0}'),
                        '_' => text.push('-'),
                        _ => {}
                    }
                }
                None => {}
            },
            // Line breaks in the RTF source itself mean nothing.
            '\n' | '\r' => {}
            _ if group.skip => {}
            _ => push_text(&mut text, c, &mut fallback_to_skip),
        }
    }
    tidy(&text)
}

#[derive(Debug, Clone, Copy)]
struct Group {
    skip: bool,
    fallback_length: u32,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            skip: false,
            fallback_length: 1,
        }
    }
}

/// Groups whose text isn't part of the document's text.
const SKIPPED_DESTINATIONS: &[&str] = &[
    "fonttbl",
    "colortbl",
    "expandedcolortbl",
    "stylesheet",
    "info",
    "pict",
    "header",
    "footer",
    "listtable",
    "listoverridetable",
    "rsidtbl",
    "generator",
    "xmlnstbl",
    "themedata",
    "colorschememapping",
    "latentstyles",
    "datastore",
    "fldinst",
    "object",
    "nonshppict",
];

fn push_text(text: &mut String, c: char, fallback_to_skip: &mut u32) {
    if *fallback_to_skip > 0 {
        *fallback_to_skip -= 1;
    } else {
        text.push(c);
    }
}

fn push_char(text: &mut String, c: Option<char>) {
    match c {
        // Unicode line and paragraph separators.
        Some('\u{2028}' | '\u{2029}') => text.push('\n'),
        Some(c) => text.push(c),
        None => {}
    }
}

/// Trailing spaces off each line, blank lines off both ends.
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let first = lines.iter().position(|line| !line.trim().is_empty());
    let last = lines.iter().rposition(|line| !line.trim().is_empty());
    match (first, last) {
        (Some(first), Some(last)) => lines[first..=last].join("\n"),
        _ => String::new(),
    }
}

/// A byte of the Windows-1252 code page (what `\'hh` escapes use).
fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_macos_rtf_with_escaped_line_breaks() {
        let rtf = br"{\rtf1\ansi\ansicpg1252\cocoartf2580
\cocoatextscaling0\cocoaplatform0{\fonttbl\f0\fswiss\fcharset0 Helvetica;}
{\colortbl;\red255\green255\blue255;}
{\*\expandedcolortbl;;}
\deftab720
\pard\pardeftab720\pardirnatural\qc\partightenfactor0

\f0\fs120 \cf1 Amazing grace! How sweet the sound\
That saved a wretch like me!}";
        assert_eq!(
            to_text(rtf),
            "Amazing grace! How sweet the sound\nThat saved a wretch like me!"
        );
    }

    #[test]
    fn reads_par_line_and_escapes() {
        let rtf = br"{\rtf1 First\par Second\line Third \{braces\} and a back\\slash}";
        assert_eq!(
            to_text(rtf),
            "First\nSecond\nThird {braces} and a back\\slash"
        );
    }

    #[test]
    fn reads_unicode_and_code_page_characters() {
        // \u233 is é; its fallback "e" is skipped. \'92 is a curly
        // apostrophe in Windows-1252, \'e9 is é. A surrogate pair (an
        // emoji, rare in lyrics) isn't a character on its own: dropped.
        let rtf = br"{\rtf1\uc1 Caf\u233e, it\'92s caf\'e9 \u-10179?\u-8704?}";
        assert_eq!(to_text(rtf), "Café, it’s café");
    }

    #[test]
    fn skips_tables_and_ignorable_destinations() {
        let rtf = br"{\rtf1{\fonttbl{\f0 Arial;}}{\*\generator Riched20;}{\info{\title Not lyrics}}Words}";
        assert_eq!(to_text(rtf), "Words");
    }

    #[test]
    fn empty_and_blank_documents_give_no_text() {
        assert_eq!(to_text(b""), "");
        assert_eq!(to_text(br"{\rtf1\par\par }"), "");
    }
}
