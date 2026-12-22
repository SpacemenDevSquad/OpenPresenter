//! How text looks.

use crate::color::Color;
use crate::defaults::{DEFAULT_FONT_FAMILY, DEFAULT_FONT_FRACTION};
use crate::frame::SlideSize;
use crate::text::effects::{LetterOutline, TextShadow};
use serde::{Deserialize, Serialize};

/// How the lines of a text box line up across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextAlignment {
    /// Lines start at the left edge.
    Left,
    /// Lines are centered.
    #[default]
    Center,
    /// Lines end at the right edge.
    Right,
    /// Wrapped lines are stretched to both edges (the last line of each
    /// paragraph starts at the left).
    Justify,
}

/// Where a text box's lines sit from top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum VerticalAlignment {
    /// At the top of the box.
    Top,
    /// Centered top to bottom.
    #[default]
    Middle,
    /// At the bottom of the box.
    Bottom,
}

/// Text raised above the line or lowered below it, small, like the "2" in
/// x² or H₂O; or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextRaise {
    /// On the line, at full size.
    #[default]
    Normal,
    /// Small and above the line (superscript), such as verse numbers.
    Raised,
    /// Small and below the line (subscript).
    Lowered,
}

/// How a text box's text looks. It applies to the whole box, except where
/// one of the box's [`TextSpan`]s says otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextStyle {
    /// Font family name, such as "Noto Sans". A family that isn't
    /// installed is drawn in [`DEFAULT_FONT_FAMILY`].
    pub font_family: String,
    /// Font size in slide pixels. Not used while
    /// [`autosize`](Self::autosize) is on.
    pub font_size: u32,
    /// Size the text automatically to fill the box: as large as it can be
    /// while still fitting.
    pub autosize: bool,
    /// With Autosize: never smaller than this (slide pixels), even if the
    /// text then doesn't fit (ADR-0005). `None`: no limit.
    pub autosize_min: Option<u32>,
    /// With Autosize: never larger than this (slide pixels). `None`: no
    /// limit.
    pub autosize_max: Option<u32>,
    /// Font weight, 100 (thin) to 900 (black); 400 is regular, 700 bold.
    pub weight: u16,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Raised or lowered, small.
    pub raise: TextRaise,
    /// Text color.
    pub color: Color,
    /// Line alignment across the box.
    pub alignment: TextAlignment,
    /// Show the text in capitals (what's typed is kept as typed).
    pub all_caps: bool,
    /// Where the lines sit from top to bottom (ADR-0005).
    pub vertical_alignment: VerticalAlignment,
    /// How far apart the lines are, in percent: 100 is the usual distance.
    pub line_spacing: u32,
    /// The line around the letters (ADR-0005).
    pub letter_outline: LetterOutline,
    /// The shadow behind the letters.
    pub shadow: TextShadow,
}

/// 100 percent (a function, for serde's default).
fn usual_line_spacing() -> u32 {
    100
}

/// Part of a text box's text that looks different from the rest of the box
/// (ADR-0005), such as a smaller author line under a song title. Each
/// setting that is `None` follows the box's [`TextStyle`].
///
/// `start..end` is a byte range of [`TextBox::text`](crate::TextBox::text). Ranges that don't
/// fall on character boundaries, overlap an earlier span or reach past the
/// text are ignored when drawing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct TextSpan {
    /// First byte of the part.
    pub start: usize,
    /// One past its last byte.
    pub end: usize,
    /// Font family.
    pub font_family: Option<String>,
    /// Font size in slide pixels. With Autosize, sizes keep their ratio to
    /// the box's size.
    pub font_size: Option<u32>,
    /// Font weight, 100–900.
    pub weight: Option<u16>,
    /// Italic.
    pub italic: Option<bool>,
    /// Underlined.
    pub underline: Option<bool>,
    /// Struck through.
    pub strikethrough: Option<bool>,
    /// Raised or lowered, small.
    pub raise: Option<TextRaise>,
    /// Text color (its opacity is ignored: the box's color sets the
    /// opacity of all its text).
    pub color: Option<Color>,
}

impl TextSpan {
    /// True when the span changes nothing.
    pub fn is_plain(&self) -> bool {
        self.font_family.is_none()
            && self.font_size.is_none()
            && self.weight.is_none()
            && self.italic.is_none()
            && self.underline.is_none()
            && self.strikethrough.is_none()
            && self.raise.is_none()
            && self.color.is_none()
    }
}

impl TextStyle {
    /// The style of new text boxes on slides of `size`: Noto Sans, regular,
    /// solid white, centered, 10% of the slide height, Autosize off.
    pub fn default_for(size: SlideSize) -> Self {
        Self {
            font_family: DEFAULT_FONT_FAMILY.to_string(),
            font_size: ((f64::from(size.height) * DEFAULT_FONT_FRACTION).round() as u32).max(1),
            autosize: false,
            autosize_min: None,
            autosize_max: None,
            weight: 400,
            italic: false,
            underline: false,
            strikethrough: false,
            raise: TextRaise::Normal,
            color: Color::WHITE,
            alignment: TextAlignment::Center,
            all_caps: false,
            vertical_alignment: VerticalAlignment::Middle,
            line_spacing: usual_line_spacing(),
            letter_outline: LetterOutline::default(),
            shadow: TextShadow::default(),
        }
    }
}
