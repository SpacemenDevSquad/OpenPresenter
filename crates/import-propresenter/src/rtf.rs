//! The text and its styling from the RTF that ProPresenter stores in each
//! text box.
//!
//! This is a small reader of the parts of RTF that macOS's and Windows'
//! text systems write, not a full RTF parser. It keeps the words, line
//! breaks, and for each piece of text its font, size, color, bold, italic,
//! underline, strikethrough and capitals, plus the paragraph alignment.
//! Unknown control words are ignored; the style tables are read for fonts
//! and colors, and other tables are skipped.

use std::collections::HashMap;

/// An RTF document's text and how it looks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    /// The text, with paragraphs and line breaks as `\n`. Trailing spaces
    /// are removed from each line, and blank lines from the start and end.
    pub text: String,
    /// Consecutive pieces covering all of `text`, each in one style.
    pub runs: Vec<Run>,
    /// The alignment of the first paragraph with text, if the RTF sets one.
    pub alignment: Option<Alignment>,
}

/// A piece of the text in one style.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    /// First byte of the piece in [`Document::text`].
    pub start: usize,
    /// One past its last byte.
    pub end: usize,
    /// How it looks.
    pub style: RunStyle,
}

/// How a piece of text looks. `None` where the RTF doesn't say.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunStyle {
    /// The font's name in the RTF's font table (usually a PostScript name
    /// such as "HelveticaNeue-Bold").
    pub font: Option<String>,
    /// Size in points.
    pub size: Option<f64>,
    /// Text color.
    pub color: Option<[u8; 3]>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Shown in capitals.
    pub caps: bool,
}

/// A paragraph's alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Center,
    Right,
    Justify,
}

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

/// The character formatting in effect, as RTF numbers.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Format {
    font: Option<i32>,
    half_points: Option<i32>,
    color: Option<i32>,
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    caps: bool,
}

/// What the current group's text is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Destination {
    #[default]
    Text,
    Skipped,
    FontTable,
    ColorTable,
}

#[derive(Debug, Clone, Copy)]
struct Group {
    destination: Destination,
    format: Format,
    fallback_length: u32,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            destination: Destination::Text,
            format: Format::default(),
            fallback_length: 1,
        }
    }
}

#[derive(Default)]
struct Reader {
    groups: Vec<Group>,
    chars: Vec<(char, Format)>,
    fonts: HashMap<i32, String>,
    font_being_named: Option<(i32, String)>,
    colors: Vec<Option<[u8; 3]>>,
    color_being_read: [Option<u8>; 3],
    alignment: Option<Alignment>,
    paragraph_alignment: Option<Alignment>,
    /// Fallback characters still to skip after a `\uN`.
    fallback_to_skip: u32,
}

impl Reader {
    fn group(&self) -> Group {
        self.groups.last().copied().unwrap_or_default()
    }

    fn group_mut(&mut self) -> &mut Group {
        if self.groups.is_empty() {
            self.groups.push(Group::default());
        }
        let last = self.groups.len() - 1;
        &mut self.groups[last]
    }

    fn read(&mut self, source: &str) {
        self.groups.push(Group::default());
        let mut chars = source.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' => {
                    let group = self.group();
                    self.groups.push(group);
                }
                '}' => {
                    self.end_font_name();
                    if self.groups.len() > 1 {
                        self.groups.pop();
                    }
                }
                '\\' => match chars.peek().copied() {
                    Some(letter) if letter.is_ascii_alphabetic() => {
                        let mut word = String::new();
                        while let Some(&next) =
                            chars.peek().filter(|next| next.is_ascii_alphabetic())
                        {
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
                        // One space after a control word only ends it.
                        if chars.peek() == Some(&' ') {
                            chars.next();
                        }
                        self.control_word(&word, digits.parse::<i32>().ok());
                    }
                    Some('\'') => {
                        chars.next();
                        let high = chars.next().and_then(|c| c.to_digit(16));
                        let low = chars.next().and_then(|c| c.to_digit(16));
                        if let (Some(high), Some(low)) = (high, low) {
                            // Both digits are below 16, so this fits in a byte.
                            self.text_char(windows_1252((high * 16 + low) as u8));
                        }
                    }
                    Some(escaped) => {
                        chars.next();
                        match escaped {
                            '*' => self.group_mut().destination = Destination::Skipped,
                            // A backslash before a line break is a paragraph
                            // (macOS writes line breaks this way).
                            '\n' | '\r' => self.paragraph_break(),
                            '{' | '}' | '\\' => self.text_char(escaped),
                            '~' => self.text_char('\u{a0}'),
                            '_' => self.text_char('-'),
                            _ => {}
                        }
                    }
                    None => {}
                },
                // Line breaks in the RTF source itself mean nothing.
                '\n' | '\r' => {}
                _ => self.text_char(c),
            }
        }
    }

    fn control_word(&mut self, word: &str, parameter: Option<i32>) {
        let destination = self.group().destination;
        if SKIPPED_DESTINATIONS.contains(&word) {
            self.group_mut().destination = Destination::Skipped;
            return;
        }
        match word {
            "fonttbl" => {
                self.group_mut().destination = Destination::FontTable;
                return;
            }
            "colortbl" => {
                self.group_mut().destination = Destination::ColorTable;
                return;
            }
            "uc" => {
                self.group_mut().fallback_length = parameter.unwrap_or(1).max(0).unsigned_abs();
                return;
            }
            _ => {}
        }
        match destination {
            Destination::Skipped => {}
            Destination::FontTable => {
                if word == "f" {
                    self.end_font_name();
                    self.font_being_named = parameter.map(|index| (index, String::new()));
                }
            }
            Destination::ColorTable => {
                let channel = match word {
                    "red" => Some(0),
                    "green" => Some(1),
                    "blue" => Some(2),
                    _ => None,
                };
                if let (Some(channel), Some(value)) = (channel, parameter) {
                    self.color_being_read[channel] = Some(value.clamp(0, 255) as u8);
                }
            }
            Destination::Text => self.text_control_word(word, parameter),
        }
    }

    fn text_control_word(&mut self, word: &str, parameter: Option<i32>) {
        // `\b`, `\i` … turn on; `\b0`, `\i0` … turn off.
        let on = parameter != Some(0);
        if word == "u" {
            if let Some(code) = parameter {
                // Codes above 32767 are written as negative numbers.
                let code = if code < 0 { code + 65_536 } else { code };
                match char::from_u32(code.unsigned_abs()) {
                    // Unicode line and paragraph separators.
                    Some('\u{2028}' | '\u{2029}') => self.push('\n'),
                    Some(c) => self.push(c),
                    None => {}
                }
            }
            self.fallback_to_skip = self.group().fallback_length;
            return;
        }
        self.fallback_to_skip = 0;
        let format = &mut self.group_mut().format;
        match word {
            "plain" => *format = Format::default(),
            "f" => format.font = parameter,
            "fs" => format.half_points = parameter,
            "cf" => format.color = parameter,
            "b" => format.bold = on,
            "i" => format.italic = on,
            "ul" => format.underline = on,
            "ulnone" => format.underline = false,
            "strike" => format.strikethrough = on,
            "caps" => format.caps = on,
            "pard" => self.paragraph_alignment = None,
            "ql" => self.paragraph_alignment = Some(Alignment::Left),
            "qc" => self.paragraph_alignment = Some(Alignment::Center),
            "qr" => self.paragraph_alignment = Some(Alignment::Right),
            "qj" => self.paragraph_alignment = Some(Alignment::Justify),
            "par" | "line" | "row" => self.paragraph_break(),
            "tab" | "cell" => self.push('\t'),
            "emdash" => self.push('—'),
            "endash" => self.push('–'),
            "bullet" => self.push('•'),
            "lquote" => self.push('‘'),
            "rquote" => self.push('’'),
            "ldblquote" => self.push('“'),
            "rdblquote" => self.push('”'),
            _ => {}
        }
    }

    /// A character of text (or of a table entry).
    fn text_char(&mut self, c: char) {
        if self.fallback_to_skip > 0 {
            self.fallback_to_skip -= 1;
            return;
        }
        match self.group().destination {
            Destination::Text => self.push(c),
            Destination::FontTable => {
                if c == ';' {
                    self.end_font_name();
                } else if let Some((_, name)) = &mut self.font_being_named {
                    name.push(c);
                }
            }
            Destination::ColorTable => {
                if c == ';' {
                    let [red, green, blue] = self.color_being_read;
                    // An entry with no numbers is "automatic".
                    self.colors.push(
                        (red.is_some() || green.is_some() || blue.is_some())
                            .then(|| [red.unwrap_or(0), green.unwrap_or(0), blue.unwrap_or(0)]),
                    );
                    self.color_being_read = [None; 3];
                }
            }
            Destination::Skipped => {}
        }
    }

    fn push(&mut self, c: char) {
        if self.group().destination != Destination::Text {
            return;
        }
        if c != '\n' && !c.is_whitespace() && self.alignment.is_none() {
            self.alignment = self.paragraph_alignment;
        }
        let format = self.group().format;
        self.chars.push((c, format));
    }

    fn paragraph_break(&mut self) {
        self.push('\n');
    }

    fn end_font_name(&mut self) {
        if let Some((index, name)) = self.font_being_named.take() {
            let name = name.trim().to_string();
            if !name.is_empty() {
                self.fonts.insert(index, name);
            }
        }
    }

    fn finish(mut self) -> Document {
        let chars = tidy(std::mem::take(&mut self.chars));
        let mut text = String::new();
        let mut runs: Vec<Run> = Vec::new();
        for (c, format) in chars {
            let style = self.style_of(format);
            let start = text.len();
            text.push(c);
            match runs.last_mut() {
                // A line break takes the style before it, so it doesn't
                // split a run in two.
                Some(run) if run.style == style || c == '\n' => run.end = text.len(),
                _ => runs.push(Run {
                    start,
                    end: text.len(),
                    style,
                }),
            }
        }
        Document {
            text,
            runs,
            alignment: self.alignment,
        }
    }

    fn style_of(&self, format: Format) -> RunStyle {
        RunStyle {
            font: format
                .font
                .and_then(|index| self.fonts.get(&index).cloned()),
            size: format
                .half_points
                .filter(|half_points| *half_points > 0)
                .map(|half_points| f64::from(half_points) / 2.0),
            color: format.color.and_then(|index| {
                self.colors
                    .get(usize::try_from(index).ok()?)
                    .copied()
                    .flatten()
            }),
            bold: format.bold,
            italic: format.italic,
            underline: format.underline,
            strikethrough: format.strikethrough,
            caps: format.caps,
        }
    }
}

/// Groups whose text isn't part of the document's text.
const SKIPPED_DESTINATIONS: &[&str] = &[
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
    #[test]
    fn reads_fonts_sizes_colors_and_alignment() {
        // A ProPresenter title slide: a big title, then a smaller, bold,
        // red author line in another font.
        let rtf = br"{\rtf1\ansi{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;\f1\fnil\fcharset0 Georgia-Bold;}
{\colortbl;\red255\green255\blue255;\red255\green0\blue0;}
\pard\qc\f0\fs150 \cf1 Lord Most High\
\f1\fs60 \cf2 \b Don Harris\b0 }";
        let document = parse(rtf);
        assert_eq!(document.text, "Lord Most High\nDon Harris");
        assert_eq!(document.alignment, Some(Alignment::Center));
        assert_eq!(document.runs.len(), 2, "{:?}", document.runs);
        let title = &document.runs[0];
        assert_eq!(
            (title.start, title.end),
            (0, 15),
            "the line break joins the title"
        );
        assert_eq!(title.style.font.as_deref(), Some("HelveticaNeue"));
        assert_eq!(title.style.size, Some(75.0));
        assert_eq!(title.style.color, Some([255, 255, 255]));
        let author = &document.runs[1];
        assert_eq!(&document.text[author.start..author.end], "Don Harris");
        assert_eq!(author.style.font.as_deref(), Some("Georgia-Bold"));
        assert_eq!(author.style.size, Some(30.0));
        assert_eq!(author.style.color, Some([255, 0, 0]));
        assert!(author.style.bold && !title.style.bold);
    }

    #[test]
    fn plain_resets_the_formatting_and_runs_cover_the_text() {
        let rtf = br"{\rtf1 \b\i\ul\strike\caps Loud \plain quiet}";
        let document = parse(rtf);
        assert_eq!(document.text, "Loud quiet");
        let loud = &document.runs[0].style;
        assert!(loud.bold && loud.italic && loud.underline && loud.strikethrough && loud.caps);
        assert_eq!(document.runs[1].style, RunStyle::default());
        assert_eq!(
            document.runs.last().map(|run| run.end),
            Some(document.text.len())
        );
    }
}
