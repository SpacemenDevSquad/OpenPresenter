//! Reading RTF, one character at a time.

use crate::rtf::document::{Alignment, Document, Run, RunStyle};
use crate::rtf::tidy;
use std::collections::HashMap;

/// The character formatting in effect, as RTF numbers.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Format {
    pub(crate) font: Option<i32>,
    half_points: Option<i32>,
    pub(crate) color: Option<i32>,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strikethrough: bool,
    pub(crate) caps: bool,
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
pub(crate) struct Group {
    destination: Destination,
    pub(crate) format: Format,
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
pub(crate) struct Reader {
    groups: Vec<Group>,
    pub(crate) chars: Vec<(char, Format)>,
    fonts: HashMap<i32, String>,
    font_being_named: Option<(i32, String)>,
    colors: Vec<Option<[u8; 3]>>,
    color_being_read: [Option<u8>; 3],
    pub(crate) alignment: Option<Alignment>,
    paragraph_alignment: Option<Alignment>,
    /// Fallback characters still to skip after a `\uN`.
    fallback_to_skip: u32,
}

impl Reader {
    pub(crate) fn group(&self) -> Group {
        self.groups.last().copied().unwrap_or_default()
    }

    fn group_mut(&mut self) -> &mut Group {
        if self.groups.is_empty() {
            self.groups.push(Group::default());
        }
        let last = self.groups.len() - 1;
        &mut self.groups[last]
    }

    pub(crate) fn read(&mut self, source: &str) {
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

    pub(crate) fn push(&mut self, c: char) {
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

    pub(crate) fn finish(mut self) -> Document {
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
