//! What a formatted text holds.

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
