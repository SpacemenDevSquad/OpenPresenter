//! # OpenPresenter model
//!
//! The plain data types everything else is built on: decks, slides,
//! sections, arrangements and (later) themes.
//!
//! ## Boundaries
//!
//! - **Pure data.** No file I/O, no rendering, no UI, no networking.
//! - Depends on no other OpenPresenter crate. Every other crate may depend on it.
//!
//! ## Status
//!
//! - Phase 1: [`slides_from_text`], which splits plain text into slides.
//! - Phase 3: a [`Presentation`] is a list of [`Item`]s (such as decks), each
//!   with its slides.
//! - Phase 4: the library: a [`LibraryDeck`] has a title, a category and
//!   slides; a whole [`Library`] is what `.oplib` files hold (ADR-0008).
//!   Slides are made of [`Element`]s (styled [`TextBox`]es and
//!   [`Rectangle`]s), laid out on a [`SlideSize`] chosen per presentation
//!   and per library deck (ADR-0009, ADR-0010).
//!
//! ## Changing these types changes the file format
//!
//! [`Presentation`], [`Item`] and [`Slide`] are saved in `.opp` files, and
//! [`Library`] and [`LibraryDeck`] in `.oplib` files, with `postcard`, which
//! stores no field names (ADR-0006, ADR-0008). Adding, removing or
//! reordering a field changes the format: bump the `.opp` format version and
//! add code that converts older files. They are also sent over the protocol
//! (ADR-0005), so the protocol version must be bumped too.

use serde::{Deserialize, Serialize};

/// The font used when none is chosen. It is bundled with the app, so it is
/// always available (ADR-0009).
pub const DEFAULT_FONT_FAMILY: &str = "Noto Sans";

/// How long the fade into a slide takes when its deck doesn't set one,
/// in milliseconds.
pub const DEFAULT_FADE_MS: u32 = 500;

/// The longest fade a deck can set, in milliseconds.
pub const MAX_FADE_MS: u32 = 10_000;

/// Empty space kept around a new full-slide text box, as a fraction of the
/// slide's width (left and right) and height (top and bottom).
const DEFAULT_MARGIN_FRACTION: f64 = 0.05;

/// Font size of a new text box, as a fraction of the slide height. With
/// shrink to fit on, longer text is drawn smaller.
const DEFAULT_FONT_FRACTION: f64 = 0.10;

/// The size slides are designed at, in slide pixels (ADR-0009).
///
/// Each presentation and library deck has one. Text box positions and font
/// sizes are in these pixels; a screen of another size scales the slide,
/// and a screen of another shape shows black bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlideSize {
    /// Width in slide pixels.
    pub width: u32,
    /// Height in slide pixels.
    pub height: u32,
}

impl SlideSize {
    /// 16:9, the default.
    pub const WIDESCREEN: Self = Self {
        width: 1920,
        height: 1080,
    };
    /// 16:10.
    pub const WIDE: Self = Self {
        width: 1920,
        height: 1200,
    };
    /// 4:3, for older projectors.
    pub const STANDARD: Self = Self {
        width: 1440,
        height: 1080,
    };
    /// The sizes the editor offers, with their names.
    pub const PRESETS: [(&'static str, Self); 3] = [
        ("16:9", Self::WIDESCREEN),
        ("16:10", Self::WIDE),
        ("4:3", Self::STANDARD),
    ];
}

impl Default for SlideSize {
    fn default() -> Self {
        Self::WIDESCREEN
    }
}

/// A color with opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    /// Red, 0–255.
    pub red: u8,
    /// Green, 0–255.
    pub green: u8,
    /// Blue, 0–255.
    pub blue: u8,
    /// Opacity, 0 (invisible) to 255 (solid).
    pub alpha: u8,
}

impl Color {
    /// Solid white, the default text color.
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);
    /// Solid black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    /// A solid color from its red, green and blue parts.
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, 0xFF)
    }

    /// A color from its red, green, blue and opacity parts.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Fully transparent: no color at all.
    pub const fn transparent() -> Self {
        Self::rgba(0, 0, 0, 0)
    }

    /// Solid white (a function, for serde defaults).
    pub const fn white() -> Self {
        Self::WHITE
    }

    /// The color as `#RRGGBB`, or `#RRGGBBAA` when it isn't solid.
    pub fn to_hex(self) -> String {
        let rgb = format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue);
        if self.alpha == 0xFF {
            rgb
        } else {
            format!("{rgb}{:02X}", self.alpha)
        }
    }

    /// Reads `#RRGGBB` or `#RRGGBBAA` (the `#` is optional, any capitals,
    /// spaces around it allowed). `None` for anything else.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().trim_start_matches('#');
        if !matches!(digits.len(), 6 | 8) || !digits.chars().all(|digit| digit.is_ascii_hexdigit())
        {
            return None;
        }
        let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        let alpha = if digits.len() == 8 { part(6)? } else { 0xFF };
        Some(Self::rgba(part(0)?, part(2)?, part(4)?, alpha))
    }
}

/// Where an element sits on its slide, in slide pixels from the slide's
/// top-left corner. An element may reach past the slide's edges.
///
/// A turned element (`rotation`, Phase 10, ADR-0060) is this box turned
/// about its center: `x`, `y`, `width` and `height` are the box before
/// turning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Frame {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width (at least 1).
    pub width: u32,
    /// Height (at least 1).
    pub height: u32,
    /// How far the element is turned clockwise about its center, in whole
    /// degrees (0 to 359). Sounds are never turned.
    #[serde(default)]
    pub rotation: i32,
}

impl Frame {
    /// A frame of `width` x `height` centered on a slide of `size`.
    pub fn centered(size: SlideSize, width: u32, height: u32) -> Self {
        Self {
            x: (i64::from(size.width) - i64::from(width)) as i32 / 2,
            y: (i64::from(size.height) - i64::from(height)) as i32 / 2,
            width: width.max(1),
            height: height.max(1),
            rotation: 0,
        }
    }

    /// The frame stretched by `scale_x` and `scale_y` (still turned as far).
    fn scaled(self, scale_x: f64, scale_y: f64) -> Self {
        Self {
            x: (f64::from(self.x) * scale_x).round() as i32,
            y: (f64::from(self.y) * scale_y).round() as i32,
            width: ((f64::from(self.width) * scale_x).round() as u32).max(1),
            height: ((f64::from(self.height) * scale_y).round() as u32).max(1),
            rotation: self.rotation,
        }
    }

    /// Whether the element is turned.
    pub fn is_rotated(&self) -> bool {
        self.rotation.rem_euclid(360) != 0
    }

    /// The upright box around the turned frame (itself when not turned),
    /// for snapping and for selecting with a dragged box.
    pub fn bounds(&self) -> Frame {
        if !self.is_rotated() {
            return *self;
        }
        let radians = f64::from(self.rotation).to_radians();
        let (sin, cos) = (radians.sin().abs(), radians.cos().abs());
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        let bounds_width = width * cos + height * sin;
        let bounds_height = width * sin + height * cos;
        let center_x = f64::from(self.x) + width / 2.0;
        let center_y = f64::from(self.y) + height / 2.0;
        Frame {
            x: (center_x - bounds_width / 2.0).round() as i32,
            y: (center_y - bounds_height / 2.0).round() as i32,
            width: (bounds_width.round() as u32).max(1),
            height: (bounds_height.round() as u32).max(1),
            rotation: 0,
        }
    }
}

/// `degrees` as a turn between 0 and 359.
pub fn normalized_rotation(degrees: i32) -> i32 {
    degrees.rem_euclid(360)
}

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
    /// text then doesn't fit (ADR-0028). `None`: no limit.
    #[serde(default)]
    pub autosize_min: Option<u32>,
    /// With Autosize: never larger than this (slide pixels). `None`: no
    /// limit.
    #[serde(default)]
    pub autosize_max: Option<u32>,
    /// Font weight, 100 (thin) to 900 (black); 400 is regular, 700 bold.
    pub weight: u16,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Text color.
    pub color: Color,
    /// Line alignment across the box.
    pub alignment: TextAlignment,
    /// Show the text in capitals (what's typed is kept as typed).
    #[serde(default)]
    pub all_caps: bool,
    /// Where the lines sit from top to bottom (ADR-0017).
    #[serde(default)]
    pub vertical_alignment: VerticalAlignment,
}

/// Part of a text box's text that looks different from the rest of the box
/// (ADR-0017), such as a smaller author line under a song title. Each
/// setting that is `None` follows the box's [`TextStyle`].
///
/// `start..end` is a byte range of [`TextBox::text`]. Ranges that don't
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
            color: Color::WHITE,
            alignment: TextAlignment::Center,
            all_caps: false,
            vertical_alignment: VerticalAlignment::Middle,
        }
    }
}

/// A box of text on a slide.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextBox {
    /// Where the box is.
    pub frame: Frame,
    /// The text. May contain `\n` line breaks.
    pub text: String,
    /// How the text looks.
    pub style: TextStyle,
    /// Background color (fully transparent for none).
    #[serde(default = "Color::transparent")]
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline. Drawn inside the
    /// frame.
    #[serde(default)]
    pub stroke_width: u32,
    /// Outline pattern.
    #[serde(default)]
    pub stroke_style: StrokeStyle,
    /// Outline color.
    #[serde(default = "Color::white")]
    pub stroke_color: Color,
    /// Corner radius of the background and outline, in slide pixels.
    #[serde(default)]
    pub corner_radius: u32,
    /// Parts of the text styled differently from the box, in order
    /// (ADR-0017). Usually empty.
    #[serde(default)]
    pub spans: Vec<TextSpan>,
    /// On a theme (ADR-0026): this box receives the text of imported
    /// songs, this many lines per slide. `None` on every other box. At
    /// most one box of a theme has it.
    #[serde(default)]
    pub import_lines: Option<u32>,
    /// On a screen (ADR-0035): this box shows the text of a slide (the
    /// live one, or the one before or after it) instead of its own.
    #[serde(default)]
    pub text_source: Option<TextSource>,
    /// The element's class name, for macros to find it (ADR-0035). Empty
    /// for none.
    #[serde(default)]
    pub class: String,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
}

/// Which slide's text a screen's text box shows (ADR-0035): all the text
/// on that slide, from every text box, one after another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextSource {
    /// The live slide.
    CurrentSlide,
    /// The slide before the live one (disabled slides are skipped).
    PreviousSlide,
    /// The slide after the live one (disabled slides are skipped).
    NextSlide,
}

impl TextSource {
    /// What the box shows in the editor, where there is no live slide.
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::CurrentSlide => "Current slide",
            Self::PreviousSlide => "Previous slide",
            Self::NextSlide => "Next slide",
        }
    }
}

impl TextBox {
    /// A box filling a slide of `size` inside a 5% margin, in the default
    /// style. Text imports make one per slide.
    pub fn filling(size: SlideSize, text: impl Into<String>) -> Self {
        let margin_x = (f64::from(size.width) * DEFAULT_MARGIN_FRACTION).round() as u32;
        let margin_y = (f64::from(size.height) * DEFAULT_MARGIN_FRACTION).round() as u32;
        Self {
            frame: Frame {
                x: margin_x as i32,
                y: margin_y as i32,
                width: size.width.saturating_sub(2 * margin_x).max(1),
                height: size.height.saturating_sub(2 * margin_y).max(1),
                rotation: 0,
            },
            text: text.into(),
            style: TextStyle::default_for(size),
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            spans: Vec::new(),
            import_lines: None,
            text_source: None,
            class: String::new(),
            hidden: false,
        }
    }

    /// What a theme's import box shows (ADR-0027): "Text" once per line it
    /// holds, so it can be styled and sized but not typed into.
    pub fn import_placeholder(lines: u32) -> String {
        vec!["Text"; lines.max(1) as usize].join("\n")
    }

    /// Makes this box a theme's import box holding `lines` lines (showing
    /// its placeholder), or with `None` an ordinary box again (keeping the
    /// placeholder text, which can then be edited).
    pub fn set_import_lines(&mut self, lines: Option<u32>) {
        self.import_lines = lines;
        if let Some(lines) = lines {
            self.text = Self::import_placeholder(lines);
            // The placeholder takes the box's own style.
            self.spans.clear();
        }
    }

    /// The text split into consecutive pieces that cover all of it, each
    /// with the span that styles it (`None`: the box's style). Spans that
    /// are out of order, overlapping, empty, past the end of the text or
    /// not on character boundaries are skipped.
    pub fn pieces(&self) -> Vec<(std::ops::Range<usize>, Option<&TextSpan>)> {
        let text = &self.text;
        let mut pieces = Vec::new();
        let mut position = 0;
        for span in &self.spans {
            let valid = span.start >= position
                && span.start < span.end
                && span.end <= text.len()
                && text.is_char_boundary(span.start)
                && text.is_char_boundary(span.end);
            if !valid {
                continue;
            }
            if span.start > position {
                pieces.push((position..span.start, None));
            }
            pieces.push((span.start..span.end, Some(span)));
            position = span.end;
        }
        if position < text.len() || pieces.is_empty() {
            pieces.push((position..text.len(), None));
        }
        pieces
    }

    /// Replaces the text, moving the spans with it: text typed before or
    /// after a span shifts it, text typed inside it becomes part of it, and
    /// a span whose text was deleted is dropped.
    pub fn set_text(&mut self, text: String) {
        let old = &self.text;
        // The changed part: everything between the common start and end.
        let prefix = common_prefix(old, &text);
        let suffix = common_suffix(&old[prefix..], &text[prefix..]);
        let old_changed_end = old.len() - suffix;
        let new_changed_end = text.len() - suffix;
        let moved = |offset: usize, is_end: bool| {
            if offset < prefix || (offset == prefix && !is_end) {
                offset
            } else if offset >= old_changed_end {
                offset - old_changed_end + new_changed_end
            } else {
                // Inside the change: the end follows the typed text.
                if is_end { new_changed_end } else { prefix }
            }
        };
        for span in &mut self.spans {
            span.start = moved(span.start, false);
            span.end = moved(span.end, true);
        }
        self.spans.retain(|span| span.start < span.end);
        self.text = text;
    }

    /// Splits the box at byte `at` (Reflow's Insert Slide Break, ADR-0059):
    /// this box keeps the text before it and returns a copy with the text
    /// after it. Styled parts go with their text. `at` past the end (or not
    /// on a character boundary) is moved back to the nearest boundary.
    pub fn split_off(&mut self, at: usize) -> TextBox {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        let mut after = self.clone();
        after.text = self.text[at..].to_string();
        after.spans = self
            .spans
            .iter()
            .filter(|span| span.end > at)
            .map(|span| TextSpan {
                start: span.start.saturating_sub(at),
                end: span.end - at,
                ..span.clone()
            })
            .collect();
        self.text.truncate(at);
        self.spans.retain(|span| span.start < at);
        for span in &mut self.spans {
            span.end = span.end.min(at);
        }
        after
    }

    /// Adds `other`'s text (with its styled parts) after this box's, on a
    /// new line (Reflow joining two slides, ADR-0059). Nothing is added
    /// for an empty `other`; an empty box simply takes its text.
    pub fn append(&mut self, other: &TextBox) {
        if other.text.is_empty() {
            return;
        }
        let shift = if self.text.is_empty() {
            0
        } else {
            self.text.push('\n');
            self.text.len()
        };
        self.text.push_str(&other.text);
        self.spans.extend(other.spans.iter().map(|span| TextSpan {
            start: span.start + shift,
            end: span.end + shift,
            ..span.clone()
        }));
    }

    /// Clears one setting from every span (the toolbar restyles the whole
    /// box), dropping spans that no longer change anything.
    pub fn clear_spans(&mut self, clear: impl Fn(&mut TextSpan)) {
        for span in &mut self.spans {
            clear(span);
        }
        self.spans.retain(|span| !span.is_plain());
    }

    /// Changes the style of the text in `range` (bytes) only, such as making
    /// one word bold (ADR-0018). `change` gets the part's span (empty where
    /// the text had none) and the box's style. Afterwards spans that repeat
    /// the box's style are tidied away and neighbors that look the same are
    /// joined. An end inside a character is moved to that character's
    /// start.
    pub fn style_range(
        &mut self,
        range: std::ops::Range<usize>,
        change: impl Fn(&mut TextSpan, &TextStyle),
    ) {
        let floor = |offset: usize| {
            let mut offset = offset.min(self.text.len());
            while !self.text.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        };
        let (start, end) = (floor(range.start), floor(range.end));
        if start >= end {
            return;
        }
        // Every piece of the text with its own copy of its span, split at
        // the range's ends.
        let mut pieces: Vec<TextSpan> = Vec::new();
        for (piece, span) in self.pieces() {
            let mut cuts = vec![piece.start];
            cuts.extend(
                [start, end]
                    .into_iter()
                    .filter(|cut| piece.contains(cut) && *cut > piece.start),
            );
            cuts.push(piece.end);
            for window in cuts.windows(2) {
                let mut part = span.cloned().unwrap_or_default();
                part.start = window[0];
                part.end = window[1];
                if part.start < part.end {
                    pieces.push(part);
                }
            }
        }
        for part in &mut pieces {
            if part.start >= start && part.end <= end {
                change(part, &self.style);
            }
        }
        self.spans = tidy_spans(pieces, &self.style);
    }

    /// The style of the text at byte `offset`: the box's style with the
    /// span there (if any) on top. At the very end of the text, the style
    /// of its last character.
    pub fn style_at(&self, offset: usize) -> TextStyle {
        let span = self.spans.iter().find(|span| {
            (span.start..span.end).contains(&offset)
                || (offset == self.text.len() && span.end == offset && span.start < span.end)
        });
        self.resolved(span)
    }

    /// The styles used in `range` (bytes): one per differently styled
    /// piece of text it touches, so a toolbar can show "Multiple" where
    /// they differ. An empty range gives the style at its position.
    pub fn styles_in(&self, range: std::ops::Range<usize>) -> Vec<TextStyle> {
        if range.start >= range.end {
            return vec![self.style_at(range.start)];
        }
        let styles: Vec<TextStyle> = self
            .pieces()
            .into_iter()
            .filter(|(piece, _)| piece.start < range.end && piece.end > range.start)
            .map(|(_, span)| self.resolved(span))
            .collect();
        if styles.is_empty() {
            vec![self.style.clone()]
        } else {
            styles
        }
    }

    /// The box's style with `span`'s settings on top.
    fn resolved(&self, span: Option<&TextSpan>) -> TextStyle {
        let mut style = self.style.clone();
        if let Some(span) = span {
            if let Some(family) = &span.font_family {
                family.clone_into(&mut style.font_family);
            }
            style.font_size = span.font_size.unwrap_or(style.font_size);
            style.weight = span.weight.unwrap_or(style.weight);
            style.italic = span.italic.unwrap_or(style.italic);
            style.underline = span.underline.unwrap_or(style.underline);
            style.strikethrough = span.strikethrough.unwrap_or(style.strikethrough);
            style.color = span.color.unwrap_or(style.color);
        }
        style
    }

    /// The text as drawn: in capitals if the style says so.
    pub fn shown_text(&self) -> std::borrow::Cow<'_, str> {
        if self.style.all_caps {
            std::borrow::Cow::Owned(self.text.to_uppercase())
        } else {
            std::borrow::Cow::Borrowed(&self.text)
        }
    }
}

/// Spans from consecutive parts of a text: settings equal to the box's
/// `style` are dropped, parts that change nothing are left out, and
/// neighbors that look the same are joined.
fn tidy_spans(parts: Vec<TextSpan>, style: &TextStyle) -> Vec<TextSpan> {
    let mut spans: Vec<TextSpan> = Vec::new();
    for mut part in parts {
        if part.font_family.as_deref() == Some(style.font_family.as_str()) {
            part.font_family = None;
        }
        if part.font_size == Some(style.font_size) {
            part.font_size = None;
        }
        if part.weight == Some(style.weight) {
            part.weight = None;
        }
        if part.italic == Some(style.italic) {
            part.italic = None;
        }
        if part.underline == Some(style.underline) {
            part.underline = None;
        }
        if part.strikethrough == Some(style.strikethrough) {
            part.strikethrough = None;
        }
        if part.color == Some(style.color) {
            part.color = None;
        }
        if part.is_plain() {
            continue;
        }
        let same_look = |a: &TextSpan, b: &TextSpan| {
            TextSpan {
                start: 0,
                end: 0,
                ..a.clone()
            } == TextSpan {
                start: 0,
                end: 0,
                ..b.clone()
            }
        };
        match spans.last_mut() {
            Some(last) if last.end == part.start && same_look(last, &part) => last.end = part.end,
            _ => spans.push(part),
        }
    }
    spans
}

/// Length in bytes of the longest common start of `a` and `b`, on a
/// character boundary.
fn common_prefix(a: &str, b: &str) -> usize {
    a.char_indices()
        .zip(b.chars())
        .find(|((_, from_a), from_b)| from_a != from_b)
        .map_or_else(|| a.len().min(b.len()), |((index, _), _)| index)
}

/// Length in bytes of the longest common end of `a` and `b`, on a character
/// boundary.
fn common_suffix(a: &str, b: &str) -> usize {
    a.chars()
        .rev()
        .zip(b.chars().rev())
        .take_while(|(from_a, from_b)| from_a == from_b)
        .map(|(c, _)| c.len_utf8())
        .sum()
}

/// How a rectangle's outline is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StrokeStyle {
    /// A continuous line.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
}

/// A rectangle on a slide, optionally with rounded corners.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rectangle {
    /// Where the rectangle is.
    pub frame: Frame,
    /// Fill color (fully transparent for no fill).
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline. The outline is
    /// drawn inside the frame.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels; 0 for square corners.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    #[serde(default)]
    pub class: String,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
}

impl Rectangle {
    /// A new rectangle in the middle of a slide of `size`: 40% x 30% of
    /// the slide, filled with the logo blue, no outline, square corners.
    pub fn new_on(size: SlideSize) -> Self {
        Self {
            frame: Frame::centered(size, size.width * 2 / 5, size.height * 3 / 10),
            fill: Color::rgb(0x3B, 0x6B, 0xFF),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
        }
    }
}

/// An ellipse on a slide: the editor's "Circle". New ones are perfect
/// circles; stretched, they become ovals filling their frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ellipse {
    /// The box the ellipse fills.
    pub frame: Frame,
    /// Fill color (fully transparent for no fill).
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline. The outline is
    /// drawn inside the frame.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    #[serde(default)]
    pub class: String,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
}

impl Ellipse {
    /// A new circle in the middle of a slide of `size`, 30% of the slide's
    /// height across, filled with the logo blue, no outline.
    pub fn new_on(size: SlideSize) -> Self {
        let across = size.height * 3 / 10;
        Self {
            frame: Frame::centered(size, across, across),
            fill: Color::rgb(0x3B, 0x6B, 0xFF),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            class: String::new(),
            hidden: false,
        }
    }
}

/// What a [`Shape`] is (Phase 10, ADR-0061).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShapeKind {
    /// Pointing up, its base along the bottom of its frame.
    Triangle,
    /// Five points, one at the top.
    Star,
    /// A heart.
    Heart,
}

/// A triangle, star or heart on a slide (Phase 10, ADR-0061). It fills its
/// frame; stretched, it stretches. Like a circle, it has a fill and an
/// outline but no corners.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shape {
    /// Which shape it is.
    pub kind: ShapeKind,
    /// The box the shape fills.
    pub frame: Frame,
    /// Fill color (fully transparent for no fill).
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    #[serde(default)]
    pub class: String,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
}

impl Shape {
    /// A new `kind` in the middle of a slide of `size`, 30% of the slide's
    /// height across, filled with the logo blue, no outline (as a new
    /// circle).
    pub fn new_on(size: SlideSize, kind: ShapeKind) -> Self {
        let across = size.height * 3 / 10;
        Self {
            kind,
            frame: Frame::centered(size, across, across),
            fill: Color::rgb(0x3B, 0x6B, 0xFF),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            class: String::new(),
            hidden: false,
        }
    }
}

/// An image's name: a fingerprint of its stored bytes, as 32 hexadecimal
/// digits (ADR-0023). The same picture added twice has the same name, so
/// it is stored once. Slides refer to images by name; the bytes live in
/// the library database and inside presentation, deck and library files.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ImageId(String);

impl ImageId {
    /// The name of an image stored as `bytes`: their 128-bit FNV-1a hash.
    /// Not a security check, only a name: two different pictures getting
    /// the same name by chance is practically impossible.
    pub fn of(bytes: &[u8]) -> Self {
        const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
        const PRIME: u128 = 0x0000000001000000000000000000013b;
        let hash = bytes.iter().fold(OFFSET, |hash, byte| {
            (hash ^ u128::from(*byte)).wrapping_mul(PRIME)
        });
        Self(format!("{hash:032x}"))
    }

    /// A name read back from storage; `None` unless it is 32 hexadecimal
    /// digits.
    pub fn from_hex(text: &str) -> Option<Self> {
        (text.len() == 32 && text.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| Self(text.to_ascii_lowercase()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How an image is stored (ADR-0023): every picture is converted to one of
/// these when it is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageKind {
    /// A still picture (photos and everything else), as WebP.
    WebP,
    /// An animated GIF, kept as a GIF: it plays on the output (ADR-0054),
    /// and shows its first frame in the editor and previews.
    Gif,
    /// A drawing, kept as SVG.
    Svg,
}

/// A video kept in the media folder (ADR-0037): what the database records
/// about it. The bytes stay in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMedia {
    /// Its name: a fingerprint of the file it was added from. It never
    /// changes, so slides keep pointing at it while it is converted
    /// (ADR-0039).
    pub id: MediaId,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Length in milliseconds (0 if unknown).
    pub duration_ms: u64,
    /// The file, relative to the media folder: `<id>.mp4` once converted,
    /// `converting/<id>.<extension>` while converting, `<id>.<extension>`
    /// if kept as it was.
    pub file: String,
    /// Converted yet, or kept as it was.
    pub state: MediaState,
    /// The name of the file it was added from, such as `Welcome.mov`
    /// (shown in the editor). Empty if unknown.
    pub name: String,
    /// A video, or a sound (ADR-0055).
    #[serde(default)]
    pub kind: MediaKind,
}

/// What a stored media file is (ADR-0055).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MediaKind {
    /// A video: H.264 with AAC sound, in MP4, once converted.
    #[default]
    Video,
    /// A sound: AAC, in M4A, once converted.
    Audio,
}

impl MediaKind {
    /// The name stored in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }

    /// From its stored name (anything unknown counts as a video).
    pub fn from_name(name: &str) -> Self {
        match name {
            "audio" => Self::Audio,
            _ => Self::Video,
        }
    }
}

/// Where a stored video is in being made ready (ADR-0039).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaState {
    /// A copy waits in the media folder's `converting` folder while it is
    /// converted to H.264 MP4.
    Converting,
    /// Stored as H.264 MP4.
    Converted,
    /// Kept as it was added (video conversion is turned off).
    Original,
    /// Converting failed; the copy is kept as it was added.
    Unconvertible,
}

impl MediaState {
    /// The name stored in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::Converting => "converting",
            Self::Converted => "converted",
            Self::Original => "original",
            Self::Unconvertible => "unconvertible",
        }
    }

    /// From its stored name (anything unknown counts as converted).
    pub fn from_name(name: &str) -> Self {
        match name {
            "converting" => Self::Converting,
            "original" => Self::Original,
            "unconvertible" => Self::Unconvertible,
            _ => Self::Converted,
        }
    }
}

/// A stored image: its bytes and what they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredImage {
    /// Its name ([`ImageId::of`] its bytes).
    pub id: ImageId,
    /// What the bytes are.
    pub kind: ImageKind,
    /// Width in pixels (an SVG's own size).
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

/// A picture on a slide (ADR-0023), stretched to its frame. It has a
/// background and outline like the other elements.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImageBox {
    /// Where the picture is.
    pub frame: Frame,
    /// Which picture.
    pub image: ImageId,
    /// Background color behind see-through parts (fully transparent for
    /// none).
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels: rounds the picture's corners too.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    #[serde(default)]
    pub class: String,
    /// How much of each side is cut off (ADR-0077); none to start.
    #[serde(default)]
    pub crop: Crop,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
}

impl ImageBox {
    /// A picture of `width` x `height` pixels, centered on a slide of
    /// `size` and as large as fits in 60% of it, keeping its shape.
    pub fn new_on(size: SlideSize, image: ImageId, width: u32, height: u32) -> Self {
        let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let scale =
            (f64::from(size.width) * 0.6 / width).min(f64::from(size.height) * 0.6 / height);
        Self {
            frame: Frame::centered(
                size,
                ((width * scale).round() as u32).max(1),
                ((height * scale).round() as u32).max(1),
            ),
            image,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
            crop: Crop::NONE,
        }
    }

    /// A picture filling a whole slide of `size` (a PowerPoint slide,
    /// ADR-0030).
    pub fn filling(size: SlideSize, image: ImageId) -> Self {
        Self {
            frame: Frame {
                x: 0,
                y: 0,
                width: size.width,
                height: size.height,
                rotation: 0,
            },
            image,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
            crop: Crop::NONE,
        }
    }
}

/// The background and outline settings every element has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Outline {
    /// Fill (background) color.
    pub fill: Color,
    /// Outline width in slide pixels; 0 for none.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels.
    pub corner_radius: u32,
}

/// Something on a slide.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Element {
    /// A box of text.
    Text(TextBox),
    /// A rectangle.
    Rectangle(Rectangle),
    /// A picture (ADR-0023).
    Image(ImageBox),
    /// An ellipse (the editor's "Circle").
    Ellipse(Ellipse),
    /// A video (ADR-0037).
    Video(VideoBox),
    /// A sound (ADR-0055): plays while its slide is live; the operator
    /// shows it as a small icon, the output not at all.
    Audio(AudioBox),
    /// A triangle, star or heart (ADR-0061).
    Shape(Shape),
    /// A live input (ADR-0073, ADR-0076): a camera, a sound input or a
    /// display.
    LiveInput(LiveInputBox),
}

/// A video file's name: a fingerprint of its bytes, as 32 hexadecimal
/// digits, like [`ImageId`] (ADR-0037). The file itself lives in the
/// media folder, named after it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MediaId(String);

impl MediaId {
    /// A name read back from storage; `None` unless it is 32 hexadecimal
    /// digits.
    pub fn from_hex(text: &str) -> Option<Self> {
        (text.len() == 32 && text.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| Self(text.to_ascii_lowercase()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Works out a [`MediaId`] from a file's bytes, fed in pieces (videos are
/// too big to hold at once): the same 128-bit FNV-1a as [`ImageId::of`].
#[derive(Debug, Clone)]
pub struct MediaHasher(u128);

impl Default for MediaHasher {
    fn default() -> Self {
        Self(0x6c62272e07bb014262b821756295c58d)
    }
}

impl MediaHasher {
    /// Adds the next piece of the file.
    pub fn update(&mut self, bytes: &[u8]) {
        const PRIME: u128 = 0x0000000001000000000000000000013b;
        for byte in bytes {
            self.0 = (self.0 ^ u128::from(*byte)).wrapping_mul(PRIME);
        }
    }

    /// The name of everything added.
    pub fn finish(&self) -> MediaId {
        MediaId(format!("{:032x}", self.0))
    }
}

/// A video on a slide (ADR-0037), stretched to its frame, with the
/// background and outline every element has.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoBox {
    /// Where the video is.
    pub frame: Frame,
    /// Which video file.
    pub media: MediaId,
    /// Start again at the end (motion backgrounds); otherwise the last
    /// frame stays.
    pub looping: bool,
    /// Background color behind the video.
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    pub class: String,
    /// How much of each side is cut off (ADR-0077); none to start.
    #[serde(default)]
    pub crop: Crop,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
    /// How bright it plays, in percent (ADR-0041): 50 is as recorded, 0
    /// black, 100 twice as bright (for dim projectors).
    #[serde(default = "VideoBox::natural_brightness")]
    pub brightness: u32,
    /// Where it starts playing, in milliseconds from the video's beginning
    /// (ADR-0042). 0 plays from the beginning.
    #[serde(default)]
    pub start_ms: u64,
    /// Where it stops (or loops back to `start_ms`), in milliseconds from
    /// the video's beginning (ADR-0042). `None` plays to the end.
    #[serde(default)]
    pub end_ms: Option<u64>,
    /// Parts left out while it plays (ADR-0044), in order, not
    /// overlapping.
    #[serde(default)]
    pub skips: Vec<VideoSkip>,
    /// How loud its sound plays, in percent (ADR-0045): 50 is as recorded,
    /// 0 silent, 100 twice as loud.
    #[serde(default = "VideoBox::natural_volume")]
    pub volume: u32,
}

/// A camera, capture card, sound input or display, as the system names it
/// (ADR-0073).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InputDevice {
    /// The system's own id for it, the same on every run: what finds it.
    pub id: String,
    /// What the user sees, such as "FaceTime HD Camera"; kept so the
    /// editor can name it while it isn't plugged in.
    pub name: String,
}

/// How much of a picture, video or live picture is cut off on each side
/// (ADR-0077), in hundredths of a percent of its whole size: 1000 is 10%.
/// The element's frame is what is left, so cropping shrinks the box and
/// the picture stays where it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Crop {
    /// Cut off the left side.
    pub left: u32,
    /// Cut off the top.
    pub top: u32,
    /// Cut off the right side.
    pub right: u32,
    /// Cut off the bottom.
    pub bottom: u32,
}

impl Crop {
    /// Nothing cut off.
    pub const NONE: Self = Self {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    /// The whole size, in the crop's units (100%).
    pub const WHOLE: u32 = 10_000;

    /// At least this much of each direction stays (1%).
    pub const LEAST_LEFT: u32 = 100;

    /// True if nothing is cut off.
    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }

    /// This crop with at least [`Self::LEAST_LEFT`] left of each direction:
    /// a side that would cut too much is cut less.
    pub fn clamped(self) -> Self {
        let most = Self::WHOLE - Self::LEAST_LEFT;
        let left = self.left.min(most);
        let top = self.top.min(most);
        Self {
            left,
            top,
            right: self.right.min(most - left),
            bottom: self.bottom.min(most - top),
        }
    }

    /// The part left, as fractions of the whole: left, top, right and
    /// bottom cut off (0.0 to 1.0).
    pub fn fractions(&self) -> [f32; 4] {
        let whole = Self::WHOLE as f32;
        [
            self.left as f32 / whole,
            self.top as f32 / whole,
            self.right as f32 / whole,
            self.bottom as f32 / whole,
        ]
    }

    /// The whole picture's place for an element at `frame` cropped like
    /// this: left, top, width, height, in the frame's units, upright (the
    /// frame's turn applies to it too).
    pub fn whole(&self, frame: Frame) -> [f64; 4] {
        let [left, top, right, bottom] = self.fractions().map(f64::from);
        let width = f64::from(frame.width) / (1.0 - left - right).max(0.01);
        let height = f64::from(frame.height) / (1.0 - top - bottom).max(0.01);
        [
            f64::from(frame.x) - width * left,
            f64::from(frame.y) - height * top,
            width,
            height,
        ]
    }

    /// The frame an element at `frame`, cropped like this, has once it is
    /// cropped like `new` instead: the picture stays where it is (also
    /// when the element is turned), and only the box changes.
    pub fn reframe(&self, frame: Frame, new: Crop) -> Frame {
        let new = new.clamped();
        let [_, _, whole_width, whole_height] = self.whole(frame);
        let [old_left, old_top, old_right, old_bottom] = self.fractions().map(f64::from);
        let [left, top, right, bottom] = new.fractions().map(f64::from);
        let width = (whole_width * (1.0 - left - right)).round().max(1.0);
        let height = (whole_height * (1.0 - top - bottom)).round().max(1.0);
        // How far the box's center moves, in its own (unturned) directions.
        let shift_x = whole_width * ((left - old_left) - (right - old_right)) / 2.0;
        let shift_y = whole_height * ((top - old_top) - (bottom - old_bottom)) / 2.0;
        let angle = f64::from(frame.rotation).to_radians();
        let (sin, cos) = angle.sin_cos();
        let center_x =
            f64::from(frame.x) + f64::from(frame.width) / 2.0 + shift_x * cos - shift_y * sin;
        let center_y =
            f64::from(frame.y) + f64::from(frame.height) / 2.0 + shift_x * sin + shift_y * cos;
        Frame {
            x: (center_x - width / 2.0).round() as i32,
            y: (center_y - height / 2.0).round() as i32,
            width: width as u32,
            height: height as u32,
            rotation: frame.rotation,
        }
    }
}

/// A live input on a slide (ADR-0073, ADR-0076): a camera or capture card,
/// a sound input, or a display of this computer. It starts with no type;
/// the editor's CONFIG section chooses one. The output engine shows (or
/// plays) it while its slide is live; the operator shows a placeholder, or
/// for sound a small microphone icon only the operator sees. A source that
/// isn't plugged in shows (or plays) nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiveInputBox {
    /// Where the picture is; a sound's icon is at its corner, always
    /// [`AudioBox::ICON_SIZE`] square.
    pub frame: Frame,
    /// What it takes in.
    pub kind: LiveKind,
    /// Which camera, sound input or display (`None` until one is chosen).
    /// A display is named by its label, as the output engine gives it.
    pub source: Option<InputDevice>,
    /// How bright a picture shows, in percent: 50 as it comes in (like a
    /// video's, ADR-0041).
    pub brightness: u32,
    /// How loud a sound plays, in percent: 50 as it comes in (ADR-0045).
    pub volume: u32,
    /// A display capture shows the mouse pointer.
    pub show_pointer: bool,
    /// Background color behind the picture.
    pub fill: Color,
    /// Outline width in slide pixels; 0 for no outline.
    pub stroke_width: u32,
    /// Outline pattern.
    pub stroke_style: StrokeStyle,
    /// Outline color.
    pub stroke_color: Color,
    /// Corner radius in slide pixels.
    pub corner_radius: u32,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    pub class: String,
    /// How much of each side is cut off (ADR-0077); none to start.
    #[serde(default)]
    pub crop: Crop,
    /// Hidden with the element list's eye (ADR-0063).
    pub hidden: bool,
}

/// What a [`LiveInputBox`] takes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum LiveKind {
    /// Nothing chosen yet: it shows nothing on the outputs.
    #[default]
    None,
    /// A camera or capture card's picture.
    Video,
    /// A sound input (a microphone, or a capture card's sound).
    Audio,
    /// A display of this computer.
    Display,
}

impl LiveKind {
    /// In the order of the editor's Input menu.
    pub const ALL: [Self; 4] = [Self::None, Self::Video, Self::Audio, Self::Display];

    /// Its place in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|kind| *kind == self)
            .unwrap_or_default()
    }
}

impl LiveInputBox {
    /// A live input with no type yet, 16:9, centered on a slide of `size`
    /// and as large as fits in 60% of it, like a new video.
    pub fn new_on(size: SlideSize) -> Self {
        let picture = ImageBox::new_on(size, ImageId(String::new()), 16, 9);
        Self {
            frame: picture.frame,
            kind: LiveKind::None,
            source: None,
            brightness: VideoBox::NATURAL_BRIGHTNESS,
            volume: VideoBox::NATURAL_VOLUME,
            show_pointer: false,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            hidden: false,
            crop: Crop::NONE,
        }
    }

    /// True for a picture: a camera or a display.
    pub fn is_picture(&self) -> bool {
        matches!(self.kind, LiveKind::Video | LiveKind::Display)
    }

    /// Where its icon is drawn when it takes in sound: at `frame`'s corner,
    /// [`AudioBox::ICON_SIZE`] square, like a sound's.
    pub fn icon_frame(&self) -> Frame {
        Frame {
            width: AudioBox::ICON_SIZE,
            height: AudioBox::ICON_SIZE,
            rotation: 0,
            ..self.frame
        }
    }

    /// How much its sound is multiplied by: 1.0 at 50%.
    pub fn volume_factor(&self) -> f64 {
        f64::from(self.volume.min(100)) / f64::from(VideoBox::NATURAL_VOLUME)
    }

    /// How much its colors are multiplied by: 1.0 at 50%.
    pub fn brightness_factor(&self) -> f32 {
        self.brightness.min(100) as f32 / VideoBox::NATURAL_BRIGHTNESS as f32
    }
}

/// A sound on a slide (ADR-0055). It plays (through Settings → Audio →
/// Audio Output) while its slide is live and stops when it leaves; the same
/// sound on the next slide carries on. The operator shows it as a small
/// icon at `frame`, which can be moved but not resized; the output never
/// draws it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioBox {
    /// Where its icon is; always [`AudioBox::ICON_SIZE`] square.
    pub frame: Frame,
    /// Which sound file.
    pub media: MediaId,
    /// Start again at the end.
    pub looping: bool,
    /// Where it starts playing, in milliseconds (ADR-0042).
    #[serde(default)]
    pub start_ms: u64,
    /// Where it stops; `None` at the end (ADR-0042).
    #[serde(default)]
    pub end_ms: Option<u64>,
    /// Parts left out (ADR-0044).
    #[serde(default)]
    pub skips: Vec<VideoSkip>,
    /// How loud, in percent: 50 is as recorded (ADR-0045).
    #[serde(default = "VideoBox::natural_volume")]
    pub volume: u32,
    /// The element's class name, for macros (ADR-0035). Empty for none.
    pub class: String,
    /// Hidden with the element list's eye (ADR-0063): drawn nowhere and
    /// never played; the editor can't select or move it.
    #[serde(default)]
    pub hidden: bool,
}

impl AudioBox {
    /// The icon's size, in slide pixels (on a 1920-wide slide).
    pub const ICON_SIZE: u32 = 240;

    /// Where its icon is drawn: at `frame`'s corner, always
    /// [`Self::ICON_SIZE`] square (sounds saved when the icon was smaller
    /// show at today's size).
    pub fn icon_frame(&self) -> Frame {
        Frame {
            width: Self::ICON_SIZE,
            height: Self::ICON_SIZE,
            ..self.frame
        }
    }

    /// A sound, its icon in the middle of a slide of `size`.
    pub fn new_on(size: SlideSize, media: MediaId) -> Self {
        let side = Self::ICON_SIZE;
        Self {
            frame: Frame {
                x: (size.width.saturating_sub(side) / 2) as i32,
                y: (size.height.saturating_sub(side) / 2) as i32,
                width: side,
                height: side,
                rotation: 0,
            },
            media,
            looping: false,
            start_ms: 0,
            end_ms: None,
            skips: Vec::new(),
            volume: VideoBox::NATURAL_VOLUME,
            class: String::new(),
            hidden: false,
        }
    }

    /// The parts that play, in order ([`play_parts`]).
    pub fn play_parts(&self) -> Vec<(u64, Option<u64>)> {
        play_parts(self.start_ms, self.end_ms, &self.skips)
    }

    /// How much its sound is multiplied by: 1.0 at 50%.
    pub fn volume_factor(&self) -> f64 {
        f64::from(self.volume.min(100)) / f64::from(VideoBox::NATURAL_VOLUME)
    }
}

/// How a video or sound plays: what the Playback window sets (ADR-0042 to
/// ADR-0045, ADR-0055).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playback {
    /// Where it starts, in milliseconds.
    pub start_ms: u64,
    /// Where it stops; `None` at the end.
    pub end_ms: Option<u64>,
    /// Parts left out.
    pub skips: Vec<VideoSkip>,
    /// Start again at the end.
    pub looping: bool,
    /// How loud, in percent: 50 as recorded.
    pub volume: u32,
}

/// A part of a video that is skipped while it plays (ADR-0044), in
/// milliseconds from the video's beginning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoSkip {
    /// Where the skip begins.
    pub start_ms: u64,
    /// Where it ends: playing carries on from here.
    pub end_ms: u64,
}

/// The parts of a video that play, in order (ADR-0044): from `start_ms` to
/// `end_ms` (`None`: the video's end), without the `skips`. Each part is a
/// start and an end (`None`: the video's end). Skips outside the played
/// part, or overlapping, are allowed; a video that is all skipped plays
/// nothing (an empty list).
pub fn play_parts(
    start_ms: u64,
    end_ms: Option<u64>,
    skips: &[VideoSkip],
) -> Vec<(u64, Option<u64>)> {
    let mut skips: Vec<VideoSkip> = skips
        .iter()
        .copied()
        .filter(|skip| skip.end_ms > skip.start_ms)
        .collect();
    skips.sort_by_key(|skip| skip.start_ms);
    let before_end = |ms: u64| end_ms.is_none_or(|end| ms < end);
    let mut parts = Vec::new();
    let mut from = start_ms;
    for skip in skips {
        if skip.end_ms <= from {
            continue;
        }
        if !before_end(skip.start_ms) {
            break;
        }
        if skip.start_ms > from {
            parts.push((from, Some(skip.start_ms)));
        }
        from = skip.end_ms;
    }
    if before_end(from) {
        parts.push((from, end_ms));
    }
    parts
}

impl VideoBox {
    /// The brightness a video plays at as recorded: 50%.
    pub const NATURAL_BRIGHTNESS: u32 = 50;

    fn natural_brightness() -> u32 {
        Self::NATURAL_BRIGHTNESS
    }

    /// The volume a video plays at as recorded: 50%.
    pub const NATURAL_VOLUME: u32 = 50;

    pub(crate) fn natural_volume() -> u32 {
        Self::NATURAL_VOLUME
    }

    /// How much its sound is multiplied by: 1.0 at 50%, 0.0 at 0%, 2.0 at
    /// 100%.
    pub fn volume_factor(&self) -> f64 {
        f64::from(self.volume.min(100)) / f64::from(Self::NATURAL_VOLUME)
    }

    /// How much its colors are multiplied by: 1.0 at 50%, 0.0 at 0%, 2.0
    /// at 100%.
    pub fn brightness_factor(&self) -> f32 {
        self.brightness.min(100) as f32 / Self::NATURAL_BRIGHTNESS as f32
    }

    /// A video of `width` x `height` pixels, centered on a slide of `size`
    /// and as large as fits in 60% of it, keeping its shape, like a new
    /// picture.
    pub fn new_on(size: SlideSize, media: MediaId, width: u32, height: u32) -> Self {
        let picture = ImageBox::new_on(size, ImageId(String::new()), width, height);
        Self {
            frame: picture.frame,
            media,
            looping: false,
            fill: Color::transparent(),
            stroke_width: 0,
            stroke_style: StrokeStyle::Solid,
            stroke_color: Color::WHITE,
            corner_radius: 0,
            class: String::new(),
            brightness: Self::NATURAL_BRIGHTNESS,
            start_ms: 0,
            end_ms: None,
            skips: Vec::new(),
            volume: Self::NATURAL_VOLUME,
            hidden: false,
            crop: Crop::NONE,
        }
    }

    /// The parts that play, in order ([`play_parts`]).
    pub fn play_parts(&self) -> Vec<(u64, Option<u64>)> {
        play_parts(self.start_ms, self.end_ms, &self.skips)
    }
}

impl Element {
    /// Where the element is.
    pub fn frame(&self) -> &Frame {
        match self {
            Self::Text(text_box) => &text_box.frame,
            Self::Rectangle(rectangle) => &rectangle.frame,
            Self::Image(image) => &image.frame,
            Self::Video(video) => &video.frame,
            Self::Audio(audio) => &audio.frame,
            Self::Ellipse(ellipse) => &ellipse.frame,
            Self::Shape(shape) => &shape.frame,
            Self::LiveInput(live) => &live.frame,
        }
    }

    /// Where the element is, to change it.
    pub fn frame_mut(&mut self) -> &mut Frame {
        match self {
            Self::Text(text_box) => &mut text_box.frame,
            Self::Rectangle(rectangle) => &mut rectangle.frame,
            Self::Image(image) => &mut image.frame,
            Self::Video(video) => &mut video.frame,
            Self::Audio(audio) => &mut audio.frame,
            Self::Ellipse(ellipse) => &mut ellipse.frame,
            Self::Shape(shape) => &mut shape.frame,
            Self::LiveInput(live) => &mut live.frame,
        }
    }

    /// The element's background and outline.
    pub fn outline(&self) -> Outline {
        match self {
            Self::Text(text_box) => Outline {
                fill: text_box.fill,
                stroke_width: text_box.stroke_width,
                stroke_style: text_box.stroke_style,
                stroke_color: text_box.stroke_color,
                corner_radius: text_box.corner_radius,
            },
            Self::Rectangle(rectangle) => Outline {
                fill: rectangle.fill,
                stroke_width: rectangle.stroke_width,
                stroke_style: rectangle.stroke_style,
                stroke_color: rectangle.stroke_color,
                corner_radius: rectangle.corner_radius,
            },
            Self::Image(image) => Outline {
                fill: image.fill,
                stroke_width: image.stroke_width,
                stroke_style: image.stroke_style,
                stroke_color: image.stroke_color,
                corner_radius: image.corner_radius,
            },
            // A sound has no background or outline: only its icon shows,
            // and only in the operator.
            Self::Audio(_) => Outline {
                fill: Color::transparent(),
                stroke_width: 0,
                stroke_style: StrokeStyle::Solid,
                stroke_color: Color::WHITE,
                corner_radius: 0,
            },
            Self::Video(video) => Outline {
                fill: video.fill,
                stroke_width: video.stroke_width,
                stroke_style: video.stroke_style,
                stroke_color: video.stroke_color,
                corner_radius: video.corner_radius,
            },
            Self::LiveInput(live) => Outline {
                fill: live.fill,
                stroke_width: live.stroke_width,
                stroke_style: live.stroke_style,
                stroke_color: live.stroke_color,
                corner_radius: live.corner_radius,
            },
            Self::Ellipse(ellipse) => Outline {
                fill: ellipse.fill,
                stroke_width: ellipse.stroke_width,
                stroke_style: ellipse.stroke_style,
                stroke_color: ellipse.stroke_color,
                corner_radius: 0,
            },
            Self::Shape(shape) => Outline {
                fill: shape.fill,
                stroke_width: shape.stroke_width,
                stroke_style: shape.stroke_style,
                stroke_color: shape.stroke_color,
                corner_radius: 0,
            },
        }
    }

    /// Changes the element's background and outline.
    pub fn set_outline(&mut self, outline: Outline) {
        let Outline {
            fill,
            stroke_width,
            stroke_style,
            stroke_color,
            corner_radius,
        } = outline;
        match self {
            Self::Text(text_box) => {
                text_box.fill = fill;
                text_box.stroke_width = stroke_width;
                text_box.stroke_style = stroke_style;
                text_box.stroke_color = stroke_color;
                text_box.corner_radius = corner_radius;
            }
            Self::Rectangle(rectangle) => {
                rectangle.fill = fill;
                rectangle.stroke_width = stroke_width;
                rectangle.stroke_style = stroke_style;
                rectangle.stroke_color = stroke_color;
                rectangle.corner_radius = corner_radius;
            }
            Self::Image(image) => {
                image.fill = fill;
                image.stroke_width = stroke_width;
                image.stroke_style = stroke_style;
                image.stroke_color = stroke_color;
                image.corner_radius = corner_radius;
            }
            Self::Video(video) => {
                video.fill = fill;
                video.stroke_width = stroke_width;
                video.stroke_style = stroke_style;
                video.stroke_color = stroke_color;
                video.corner_radius = corner_radius;
            }
            Self::LiveInput(live) => {
                live.fill = fill;
                live.stroke_width = stroke_width;
                live.stroke_style = stroke_style;
                live.stroke_color = stroke_color;
                live.corner_radius = corner_radius;
            }
            Self::Audio(_) => {}
            // An ellipse has no corners.
            Self::Ellipse(ellipse) => {
                ellipse.fill = fill;
                ellipse.stroke_width = stroke_width;
                ellipse.stroke_style = stroke_style;
                ellipse.stroke_color = stroke_color;
            }
            // Nor does a triangle, star or heart.
            Self::Shape(shape) => {
                shape.fill = fill;
                shape.stroke_width = stroke_width;
                shape.stroke_style = stroke_style;
                shape.stroke_color = stroke_color;
            }
        }
    }

    /// The element stretched by `scale_x` and `scale_y`; sizes that aren't
    /// tied to a direction (font size, outline, corners) follow `scale`.
    fn scaled(&self, scale_x: f64, scale_y: f64, scale: f64) -> Self {
        let by = |value: u32| (f64::from(value) * scale).round() as u32;
        match self {
            Self::Text(text_box) => Self::Text(TextBox {
                frame: text_box.frame.scaled(scale_x, scale_y),
                style: TextStyle {
                    font_size: by(text_box.style.font_size).max(1),
                    ..text_box.style.clone()
                },
                stroke_width: by(text_box.stroke_width),
                corner_radius: by(text_box.corner_radius),
                spans: text_box
                    .spans
                    .iter()
                    .map(|span| TextSpan {
                        font_size: span.font_size.map(|size| by(size).max(1)),
                        ..span.clone()
                    })
                    .collect(),
                ..text_box.clone()
            }),
            Self::Rectangle(rectangle) => Self::Rectangle(Rectangle {
                frame: rectangle.frame.scaled(scale_x, scale_y),
                stroke_width: by(rectangle.stroke_width),
                corner_radius: by(rectangle.corner_radius),
                ..rectangle.clone()
            }),
            Self::Image(image) => Self::Image(ImageBox {
                frame: image.frame.scaled(scale_x, scale_y),
                stroke_width: by(image.stroke_width),
                corner_radius: by(image.corner_radius),
                ..image.clone()
            }),
            Self::Video(video) => Self::Video(VideoBox {
                frame: video.frame.scaled(scale_x, scale_y),
                stroke_width: by(video.stroke_width),
                corner_radius: by(video.corner_radius),
                ..video.clone()
            }),
            Self::LiveInput(live) => Self::LiveInput(LiveInputBox {
                frame: live.frame.scaled(scale_x, scale_y),
                stroke_width: by(live.stroke_width),
                corner_radius: by(live.corner_radius),
                ..live.clone()
            }),
            Self::Ellipse(ellipse) => Self::Ellipse(Ellipse {
                frame: ellipse.frame.scaled(scale_x, scale_y),
                stroke_width: by(ellipse.stroke_width),
                ..ellipse.clone()
            }),
            Self::Shape(shape) => Self::Shape(Shape {
                frame: shape.frame.scaled(scale_x, scale_y),
                stroke_width: by(shape.stroke_width),
                ..shape.clone()
            }),
            // Its icon moves with the slide but keeps its size.
            Self::Audio(audio) => {
                let moved = audio.frame.scaled(scale_x, scale_y);
                Self::Audio(AudioBox {
                    frame: Frame {
                        width: audio.frame.width,
                        height: audio.frame.height,
                        ..moved
                    },
                    ..audio.clone()
                })
            }
        }
    }

    /// Whether the element is hidden (ADR-0063): drawn nowhere, never
    /// played, and not selectable in the editor.
    pub fn hidden(&self) -> bool {
        match self {
            Self::Text(text_box) => text_box.hidden,
            Self::Rectangle(rectangle) => rectangle.hidden,
            Self::Image(image) => image.hidden,
            Self::Ellipse(ellipse) => ellipse.hidden,
            Self::Shape(shape) => shape.hidden,
            Self::Video(video) => video.hidden,
            Self::Audio(audio) => audio.hidden,
            Self::LiveInput(live) => live.hidden,
        }
    }

    /// Hides or shows the element.
    pub fn set_hidden(&mut self, hidden: bool) {
        match self {
            Self::Text(text_box) => text_box.hidden = hidden,
            Self::Rectangle(rectangle) => rectangle.hidden = hidden,
            Self::Image(image) => image.hidden = hidden,
            Self::Ellipse(ellipse) => ellipse.hidden = hidden,
            Self::Shape(shape) => shape.hidden = hidden,
            Self::Video(video) => video.hidden = hidden,
            Self::Audio(audio) => audio.hidden = hidden,
            Self::LiveInput(live) => live.hidden = hidden,
        }
    }

    /// How it is cropped, if it can be (ADR-0077): pictures, videos and
    /// live pictures.
    pub fn crop(&self) -> Option<Crop> {
        match self {
            Self::Image(image) => Some(image.crop),
            Self::Video(video) => Some(video.crop),
            Self::LiveInput(live) if live.is_picture() => Some(live.crop),
            _ => None,
        }
    }

    /// Crops it like `crop` (nothing for elements that can't be): its box
    /// shrinks or grows, the picture staying where it is.
    pub fn set_crop(&mut self, crop: Crop) {
        let crop = crop.clamped();
        let Some(old) = self.crop() else {
            return;
        };
        let frame = old.reframe(*self.frame(), crop);
        *self.frame_mut() = frame;
        match self {
            Self::Image(image) => image.crop = crop,
            Self::Video(video) => video.crop = crop,
            Self::LiveInput(live) => live.crop = crop,
            _ => {}
        }
    }

    /// True for an element shown as a fixed-size icon only the operator
    /// sees: a sound (ADR-0055) or a live sound input (ADR-0076). It can be
    /// moved, but not resized or turned.
    pub fn is_icon(&self) -> bool {
        match self {
            Self::Audio(_) => true,
            Self::LiveInput(live) => live.kind == LiveKind::Audio,
            _ => false,
        }
    }

    /// Where the element shows in the editor: its frame, or an icon's
    /// fixed-size square at its corner.
    pub fn shown_frame(&self) -> Frame {
        match self {
            Self::Audio(audio) => audio.icon_frame(),
            Self::LiveInput(live) if live.kind == LiveKind::Audio => live.icon_frame(),
            _ => *self.frame(),
        }
    }

    /// The element's class name (ADR-0035); empty for none.
    pub fn class(&self) -> &str {
        match self {
            Self::Text(text_box) => &text_box.class,
            Self::Rectangle(rectangle) => &rectangle.class,
            Self::Image(image) => &image.class,
            Self::Ellipse(ellipse) => &ellipse.class,
            Self::Shape(shape) => &shape.class,
            Self::Video(video) => &video.class,
            Self::Audio(audio) => &audio.class,
            Self::LiveInput(live) => &live.class,
        }
    }

    /// Changes the element's class name.
    pub fn set_class(&mut self, class: String) {
        match self {
            Self::Text(text_box) => text_box.class = class,
            Self::Rectangle(rectangle) => rectangle.class = class,
            Self::Image(image) => image.class = class,
            Self::Ellipse(ellipse) => ellipse.class = class,
            Self::Shape(shape) => shape.class = class,
            Self::Video(video) => video.class = class,
            Self::Audio(audio) => audio.class = class,
            Self::LiveInput(live) => live.class = class,
        }
    }

    /// The picture this element shows, if it is one.
    pub fn image(&self) -> Option<&ImageId> {
        match self {
            Self::Image(image) => Some(&image.image),
            Self::Text(_)
            | Self::Rectangle(_)
            | Self::Ellipse(_)
            | Self::Shape(_)
            | Self::Video(_)
            | Self::Audio(_)
            | Self::LiveInput(_) => None,
        }
    }

    /// The video this element plays, if it is one.
    pub fn video(&self) -> Option<&MediaId> {
        match self {
            Self::Video(video) => Some(&video.media),
            _ => None,
        }
    }

    /// How this video or sound plays (the Playback window's settings), if
    /// it is one (ADR-0042 to ADR-0045, ADR-0055).
    pub fn playback(&self) -> Option<Playback> {
        let (start_ms, end_ms, skips, looping, volume) = match self {
            Self::Video(video) => (
                video.start_ms,
                video.end_ms,
                &video.skips,
                video.looping,
                video.volume,
            ),
            Self::Audio(audio) => (
                audio.start_ms,
                audio.end_ms,
                &audio.skips,
                audio.looping,
                audio.volume,
            ),
            _ => return None,
        };
        Some(Playback {
            start_ms,
            end_ms,
            skips: skips.clone(),
            looping,
            volume,
        })
    }

    /// Changes how this video or sound plays; nothing for other elements.
    pub fn set_playback(&mut self, playback: Playback) {
        let Playback {
            start_ms,
            end_ms,
            skips,
            looping,
            volume,
        } = playback;
        match self {
            Self::Video(video) => {
                (
                    video.start_ms,
                    video.end_ms,
                    video.skips,
                    video.looping,
                    video.volume,
                ) = (start_ms, end_ms, skips, looping, volume);
            }
            Self::Audio(audio) => {
                (
                    audio.start_ms,
                    audio.end_ms,
                    audio.skips,
                    audio.looping,
                    audio.volume,
                ) = (start_ms, end_ms, skips, looping, volume);
            }
            _ => {}
        }
    }

    /// The video or sound this element plays, if any (ADR-0055).
    pub fn media(&self) -> Option<&MediaId> {
        match self {
            Self::Video(video) => Some(&video.media),
            Self::Audio(audio) => Some(&audio.media),
            _ => None,
        }
    }
}

/// Every picture used on `slides` (each once, in order of first use).
pub fn images_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<ImageId> {
    let mut images: Vec<ImageId> = Vec::new();
    for slide in slides {
        for image in slide.elements.iter().filter_map(Element::image) {
            if !images.contains(image) {
                images.push(image.clone());
            }
        }
    }
    images
}

/// Every video used on `slides` (each once, in order of first use).
pub fn media_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<MediaId> {
    let mut media: Vec<MediaId> = Vec::new();
    for slide in slides {
        for used in slide.elements.iter().filter_map(Element::media) {
            if !media.contains(used) {
                media.push(used.clone());
            }
        }
    }
    media
}

/// Every video used on `slides`, without sounds (each once, in order of
/// first use): what a bundle carries (ADR-0052, ADR-0056).
pub fn videos_used<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Vec<MediaId> {
    let mut videos: Vec<MediaId> = Vec::new();
    for slide in slides {
        for video in slide.elements.iter().filter_map(Element::video) {
            if !videos.contains(video) {
                videos.push(video.clone());
            }
        }
    }
    videos
}

/// One slide: what is shown on screen at a time.
///
/// A slide is a list of [`Element`]s on black, drawn in order: later
/// elements are on top, including videos (ADR-0037).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Slide {
    /// The slide's elements, back to front.
    pub elements: Vec<Element>,
    /// The section label the slide belongs to (Verse 1, Chorus…), shown
    /// only in the operator window, never on screen (ADR-0015).
    #[serde(default)]
    pub label: Option<SlideLabel>,
    /// Disabled (ADR-0019): it never goes live; Next and Previous skip it.
    /// It can still be edited, and shows dimmed in the operator window.
    #[serde(default)]
    pub disabled: bool,
}

/// A slide's section label and color. Consecutive slides of a deck with the
/// same label form a section: the first shows the label, all show the color.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlideLabel {
    /// The label, such as "Verse 1".
    pub name: String,
    /// The section's color.
    pub color: Color,
}

impl SlideLabel {
    /// The color a new label starts with: the logo violet.
    pub const DEFAULT_COLOR: Color = Color::rgb(0x8B, 0x5C, 0xF6);

    /// The colors imports give sections, in turn (the owner's choice):
    /// violet (the default), blue, red and green. See
    /// [`assign_preset_colors`].
    pub const PRESET_COLORS: [Color; 4] = [
        Color::rgba(0x8B, 0x5C, 0xF6, 0xFF),
        Color::rgba(0x3B, 0x82, 0xF6, 0xFF),
        Color::rgba(0xEF, 0x44, 0x44, 0xFF),
        Color::rgba(0x22, 0xC5, 0x5E, 0xFF),
    ];
}

/// For each of `slides`, whether it starts a section: it has a label, and
/// the slide before it (in the same deck) doesn't have the same one. Only
/// those slides show the label's text.
pub fn section_starts(slides: &[Slide]) -> Vec<bool> {
    slides
        .iter()
        .enumerate()
        .map(|(index, slide)| {
            slide.label.is_some() && (index == 0 || slides[index - 1].label != slide.label)
        })
        .collect()
}

impl Slide {
    /// A blank slide of `size`: one empty text box filling it, ready to
    /// type into.
    pub fn blank(size: SlideSize) -> Self {
        Self::from_text("", size)
    }

    /// A slide with `text` in one box that fills a slide of `size`.
    pub fn from_text(text: impl Into<String>, size: SlideSize) -> Self {
        Self {
            elements: vec![Element::Text(TextBox::filling(size, text))],
            label: None,
            disabled: false,
        }
    }

    /// The slide's text boxes, back to front.
    pub fn text_boxes(&self) -> impl Iterator<Item = &TextBox> {
        self.elements.iter().filter_map(|element| match element {
            Element::Text(text_box) => Some(text_box),
            Element::Rectangle(_)
            | Element::Image(_)
            | Element::Ellipse(_)
            | Element::Shape(_)
            | Element::Video(_)
            | Element::Audio(_)
            | Element::LiveInput(_) => None,
        })
    }

    /// Splits the slide in two at byte `at` of its text box `element`
    /// (Reflow's Insert Slide Break, ADR-0059). This slide keeps the text
    /// before it; the returned slide looks the same (background, other
    /// elements, styles) with the text after it, no section label and not
    /// disabled. The slide's other text boxes keep their text on both. A
    /// line break at the split goes (splitting between lines). `None` if
    /// `element` isn't a text box.
    pub fn split_at(&mut self, element: usize, at: usize) -> Option<Slide> {
        let Some(Element::Text(text_box)) = self.elements.get_mut(element) else {
            return None;
        };
        let mut after = text_box.split_off(at);
        // Split between lines: the line break at the split goes.
        if let Some(trimmed) = text_box.text.strip_suffix('\n') {
            let trimmed = trimmed.to_string();
            text_box.set_text(trimmed);
        } else if let Some(trimmed) = after.text.strip_prefix('\n') {
            let trimmed = trimmed.to_string();
            after.set_text(trimmed);
        }
        let mut next = self.clone();
        next.elements[element] = Element::Text(after);
        next.label = None;
        next.disabled = false;
        Some(next)
    }

    /// Joins `next` onto this slide (Reflow's Backspace at the start of a
    /// slide, ADR-0059): each of its text boxes' text goes, on a new line,
    /// into this slide's text box in the same place among the text boxes;
    /// text of boxes this slide doesn't have goes into its last text box.
    /// Apart from `next`'s text box number `joining` (counted among its
    /// text boxes: the one the join was asked from), a box whose text is
    /// the same on both slides stays as it is: a split copies the other
    /// boxes, so joining back gives the slide it was split from.
    /// The rest of `next` (its look) is dropped. A slide without text boxes
    /// takes `next`'s whole text into nothing: it returns false then, and
    /// nothing changes.
    pub fn merge(&mut self, next: &Slide, joining: usize) -> bool {
        let indices: Vec<usize> = self
            .elements
            .iter()
            .enumerate()
            .filter(|(_, element)| matches!(element, Element::Text(_)))
            .map(|(index, _)| index)
            .collect();
        let Some(&last) = indices.last() else {
            return next.text_boxes().all(|text_box| text_box.text.is_empty());
        };
        for (position, incoming) in next.text_boxes().enumerate() {
            let target = indices.get(position).copied().unwrap_or(last);
            if let Some(Element::Text(text_box)) = self.elements.get_mut(target)
                && (position == joining || text_box.text != incoming.text)
            {
                text_box.append(incoming);
            }
        }
        true
    }

    /// All the slide's text, box after box, separated by line breaks. Used
    /// for search and for labels where there is no image yet.
    pub fn text(&self) -> String {
        self.text_boxes()
            .map(|text_box| text_box.text.as_str())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The slide as it should look on slides of size `to`, when it was made
    /// for `from`: positions and sizes are stretched to match, and font
    /// sizes, outlines and corners follow the smaller of the two stretches
    /// so text still fits.
    pub fn scaled(&self, from: SlideSize, to: SlideSize) -> Self {
        if from == to || from.width == 0 || from.height == 0 {
            return self.clone();
        }
        let scale_x = f64::from(to.width) / f64::from(from.width);
        let scale_y = f64::from(to.height) / f64::from(from.height);
        let scale = scale_x.min(scale_y);
        Self {
            elements: self
                .elements
                .iter()
                .map(|element| element.scaled(scale_x, scale_y, scale))
                .collect(),
            label: self.label.clone(),
            disabled: self.disabled,
        }
    }
}

/// One entry of a presentation (playlist): a deck, or a divider.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Item {
    /// The deck's title, or the divider's text.
    pub title: String,
    /// The item's slides, in order. A divider has none.
    pub slides: Vec<Slide>,
    /// Deck or divider.
    pub kind: ItemKind,
    /// The size the deck's slides are designed at (ADR-0013). Each deck
    /// has its own; a screen of another shape shows black bars.
    pub slide_size: SlideSize,
    /// How long the fade into one of this deck's slides takes, in
    /// milliseconds; `None` for [`DEFAULT_FADE_MS`].
    pub fade_ms: Option<u32>,
    /// The song's author, copyright and CCLI number (empty for most decks
    /// that aren't songs).
    pub info: DeckInfo,
}

/// Song details kept with a deck (ADR-0016): who wrote it, its copyright
/// line and its CCLI song number. Never shown on the projector yet; CCLI
/// reporting and lyric footers can use them later.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct DeckInfo {
    /// Author(s), as one line, e.g. "John Newton".
    pub author: String,
    /// The copyright line, e.g. "Public Domain" or "2004 worshiptogether.com songs".
    pub copyright: String,
    /// The CCLI song number, or `None`.
    pub ccli_number: Option<u32>,
}

impl DeckInfo {
    /// True when nothing is filled in.
    pub fn is_empty(&self) -> bool {
        self.author.is_empty() && self.copyright.is_empty() && self.ccli_number.is_none()
    }
}

/// What an [`Item`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ItemKind {
    /// A deck (or any group of slides).
    #[default]
    Deck,
    /// A divider: a colored bar with large text that splits the playlist
    /// into sections. It has no slides and never goes live.
    Divider {
        /// The bar's color.
        color: Color,
    },
}

impl Item {
    /// A deck with these slides, made for slides of `slide_size`, with the
    /// default fade.
    pub fn deck(title: impl Into<String>, slide_size: SlideSize, slides: Vec<Slide>) -> Self {
        Self {
            title: title.into(),
            slides,
            kind: ItemKind::Deck,
            slide_size,
            fade_ms: None,
            info: DeckInfo::default(),
        }
    }

    /// A divider with this text and bar color.
    pub fn divider(title: impl Into<String>, color: Color) -> Self {
        Self {
            title: title.into(),
            slides: Vec::new(),
            kind: ItemKind::Divider { color },
            slide_size: SlideSize::default(),
            fade_ms: None,
            info: DeckInfo::default(),
        }
    }

    /// The fade into this deck's slides, in milliseconds.
    pub fn fade(&self) -> u32 {
        self.fade_ms.unwrap_or(DEFAULT_FADE_MS).min(MAX_FADE_MS)
    }

    /// True for a divider.
    pub fn is_divider(&self) -> bool {
        matches!(self.kind, ItemKind::Divider { .. })
    }
}

/// A whole presentation, such as a Sunday service: items in order.
///
/// Self-contained by design: everything needed to show it is inside, so a
/// saved `.opp` file can be copied to another computer. (Fonts are the
/// exception: a system font missing on the other computer is drawn in
/// [`DEFAULT_FONT_FAMILY`].)
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Presentation {
    /// Items in running order.
    pub items: Vec<Item>,
}

impl Presentation {
    /// Every slide of every item, in running order. Live control (next,
    /// previous, go to slide N) counts slides in this order.
    pub fn slides(&self) -> impl Iterator<Item = &Slide> {
        self.items.iter().flat_map(|item| &item.slides)
    }

    /// Every slide with the deck it belongs to, in running order.
    pub fn slides_with_decks(&self) -> impl Iterator<Item = (&Slide, &Item)> {
        self.items
            .iter()
            .flat_map(|item| item.slides.iter().map(move |slide| (slide, item)))
    }

    /// Total number of slides across all items.
    pub fn slide_count(&self) -> usize {
        self.items.iter().map(|item| item.slides.len()).sum()
    }
}

/// A one-slide design made in the Overlays tab and kept in the library
/// database: a [`Prop`] or a [`Theme`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Design {
    /// The design's name, shown in its list.
    pub name: String,
    /// The size the design is made at.
    pub slide_size: SlideSize,
    /// The design itself.
    pub slide: Slide,
    /// On a screen (ADR-0035): the live slide isn't shown on displays
    /// using it, only the screen's own elements (on black), such as the
    /// lyrics alone for a band's confidence monitor. Only the kinds of the
    /// slide's elements in [`hidden_kinds`](Self::hidden_kinds) are left
    /// out (ADR-0072).
    #[serde(default)]
    pub hide_slide: bool,
    /// On a screen with [`hide_slide`](Self::hide_slide): which kinds of
    /// the live slide's elements are left out (all, unless changed).
    #[serde(default)]
    pub hidden_kinds: HiddenKinds,
    /// On a screen (ADR-0036): displays using it fade this long (in
    /// milliseconds) instead of the deck's fade time. `None`: the deck's.
    /// On a prop (ADR-0069): how long it takes to fade on and off a
    /// display. `None`: [`PROP_FADE_MS`].
    #[serde(default)]
    pub fade_ms: Option<u32>,
}

/// How long a prop takes to fade on and off a display unless it says
/// otherwise (ADR-0069), in milliseconds.
pub const PROP_FADE_MS: u32 = 500;

/// Which kinds of the live slide's elements a screen with Hide slide
/// content leaves out (ADR-0072). Sounds aren't drawn anyway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HiddenKinds {
    /// Text boxes.
    pub text: bool,
    /// Rectangles, circles, triangles, stars and hearts.
    pub shapes: bool,
    /// Pictures.
    pub images: bool,
    /// Videos.
    pub videos: bool,
}

impl Default for HiddenKinds {
    /// Everything left out, as Hide slide content did before.
    fn default() -> Self {
        Self::ALL
    }
}

impl HiddenKinds {
    /// Every kind left out.
    pub const ALL: Self = Self {
        text: true,
        shapes: true,
        images: true,
        videos: true,
    };

    /// Whether `element` is left out.
    pub fn hides(&self, element: &Element) -> bool {
        match element {
            Element::Text(_) => self.text,
            Element::Rectangle(_) | Element::Ellipse(_) | Element::Shape(_) => self.shapes,
            Element::Image(_) => self.images,
            Element::Video(_) => self.videos,
            Element::LiveInput(live) => live.kind != LiveKind::Audio && self.videos,
            Element::Audio(_) => false,
        }
    }

    /// As a number for storing: one bit each for text, shapes, images and
    /// videos.
    pub fn bits(&self) -> u8 {
        u8::from(self.text)
            | u8::from(self.shapes) << 1
            | u8::from(self.images) << 2
            | u8::from(self.videos) << 3
    }

    /// From [`HiddenKinds::bits`].
    pub fn from_bits(bits: u8) -> Self {
        Self {
            text: bits & 1 != 0,
            shapes: bits & 2 != 0,
            images: bits & 4 != 0,
            videos: bits & 8 != 0,
        }
    }
}

impl Design {
    /// The text box imported text goes into, and how many lines it holds
    /// (ADR-0026). `None` if no box is set to receive it.
    pub fn import_box(&self) -> Option<(usize, u32)> {
        self.slide
            .elements
            .iter()
            .enumerate()
            .find_map(|(index, element)| match element {
                Element::Text(text_box) => Some((index, text_box.import_lines?)),
                _ => None,
            })
    }

    /// A copy of the design's slide with `text` in its import box, styled
    /// as that box is (ADR-0026). `None` if it has no import box.
    pub fn slide_with_text(&self, text: &str) -> Option<Slide> {
        let (index, _) = self.import_box()?;
        let mut slide = self.slide.clone();
        if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
            text_box.text = text.to_string();
            // The box's own style applies to all of the new text.
            text_box.spans.clear();
            text_box.import_lines = None;
        }
        Some(slide)
    }

    /// `slide` in this theme's look, for a deck of `size` (ADR-0026,
    /// ADR-0029): a copy of the theme, scaled to `size` if its shape
    /// differs, with the slide's text in the import box. The slide's label
    /// and whether it is disabled are kept; its other elements are not.
    /// `None` if the theme has no import box.
    pub fn applied_to(&self, slide: &Slide, size: SlideSize) -> Option<Slide> {
        let mut themed = self.slide_with_text(&slide.text())?;
        if self.slide_size != size {
            themed = themed.scaled(self.slide_size, size);
        }
        themed.label = slide.label.clone();
        themed.disabled = slide.disabled;
        Some(themed)
    }
}

/// A prop (ADR-0024): a ready-made overlay, such as a logo or a lower
/// third, shown over whatever is on screen.
pub type Prop = Design;

/// A screen (ADR-0034): a look for what a display shows, chosen per
/// display in Settings → Displays. For now a design like a prop; what it
/// does to the output comes later.
pub type Screen = Design;

/// A theme (ADR-0025): how imported songs and PowerPoints will look. For
/// now a design like a prop; what imports take from it comes later.
pub type Theme = Design;

impl Design {
    /// A new, empty design named `name`, 16:9.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            slide_size: SlideSize::default(),
            slide: Slide::default(),
            hide_slide: false,
            hidden_kinds: HiddenKinds::default(),
            fade_ms: None,
        }
    }

    /// What a display using this screen shows while slide `index` of
    /// `slides` is live, for slides of `size` (ADR-0035): the live slide
    /// (with [`hide_slide`](Self::hide_slide), without the kinds of
    /// elements it hides), with the screen's
    /// elements on top, scaled to `size`. A text box with a
    /// [`TextSource`] shows that slide's text in its own style (empty if
    /// there is no such slide).
    pub fn screen_view(&self, slides: &[Slide], index: usize, size: SlideSize) -> Slide {
        let mut view = match slides.get(index) {
            Some(live) if self.hide_slide => {
                let mut kept = live.clone();
                kept.elements
                    .retain(|element| !self.hidden_kinds.hides(element));
                kept
            }
            Some(live) => live.clone(),
            None => Slide::default(),
        };
        let screen = if self.slide_size == size {
            self.slide.clone()
        } else {
            self.slide.scaled(self.slide_size, size)
        };
        for mut element in screen.elements {
            if let Element::Text(text_box) = &mut element
                && let Some(source) = text_box.text_source
            {
                text_box.text = source_text(slides, index, source);
                text_box.spans.clear();
                text_box.text_source = None;
            }
            view.elements.push(element);
        }
        view
    }
}

/// All the text of the slide `source` names, relative to slide `index`.
/// Previous and next skip disabled slides, as the show does.
fn source_text(slides: &[Slide], index: usize, source: TextSource) -> String {
    let enabled = |position: &usize| slides.get(*position).is_some_and(|slide| !slide.disabled);
    let found = match source {
        TextSource::CurrentSlide => Some(index),
        TextSource::PreviousSlide => (0..index).rev().find(enabled),
        TextSource::NextSlide => (index + 1..slides.len()).find(enabled),
    };
    found
        .and_then(|position| slides.get(position))
        .map(Slide::text)
        .unwrap_or_default()
}

/// A deck in the library (ADR-0008).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LibraryDeck {
    /// Deck title. Two decks whose [`title_key`]s match count as the same
    /// deck.
    pub title: String,
    /// Category name, or `None` for no category.
    pub category: Option<String>,
    /// The size the deck's slides are designed at.
    pub slide_size: SlideSize,
    /// The deck's slides, in order.
    pub slides: Vec<Slide>,
    /// The deck's fade time in milliseconds, or `None` for the default.
    pub fade_ms: Option<u32>,
    /// Author, copyright and CCLI number.
    pub info: DeckInfo,
}

impl LibraryDeck {
    /// The deck as a presentation item, with its own slide size and fade
    /// (its category isn't part of it).
    pub fn to_item(&self) -> Item {
        Item {
            title: self.title.clone(),
            kind: ItemKind::Deck,
            slides: self.slides.clone(),
            slide_size: self.slide_size,
            fade_ms: self.fade_ms,
            info: self.info.clone(),
        }
    }

    /// A presentation item as a library deck (no category yet). `None` for
    /// a divider.
    pub fn from_item(item: &Item) -> Option<Self> {
        (!item.is_divider()).then(|| Self {
            title: item.title.clone(),
            category: None,
            slide_size: item.slide_size,
            slides: item.slides.clone(),
            fade_ms: item.fade_ms,
            info: item.info.clone(),
        })
    }
}

/// A whole library, as exported to and imported from `.oplib` files.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Library {
    /// Every category, including empty ones.
    pub categories: Vec<String>,
    /// Every deck.
    pub decks: Vec<LibraryDeck>,
}

/// A macro (Phase 11, ADR-0064, ADR-0065): blocks snapped together into
/// stacks on the Macros tab's canvas, as in Scratch. The blocks don't run
/// yet; they are kept as built.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Macro {
    /// Its name in the macro list.
    pub name: String,
    /// Its stacks of blocks, in the order they were placed.
    pub stacks: Vec<BlockStack>,
    /// The symbol shown with its name, to find it quickly (ADR-0067).
    #[serde(default)]
    pub symbol: MacroSymbol,
    /// Pinned: shown in the Show tab's Macros area (ADR-0067).
    #[serde(default)]
    pub pinned: bool,
    /// The key that runs it, even while another app is in front
    /// (ADR-0074), as the `global-hotkey` crate writes it: modifiers, then
    /// a W3C key code, such as `control+alt+Digit1` or `F5`. `None` for
    /// none.
    #[serde(default)]
    pub hotkey: Option<String>,
}

/// The symbols a macro can have (ADR-0067): simple line icons the
/// operator draws the same on every computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[allow(missing_docs)] // Each is named after what it shows.
pub enum MacroSymbol {
    Play,
    Pause,
    Stop,
    Next,
    Back,
    Music,
    Microphone,
    Speaker,
    Mute,
    Light,
    #[default]
    Star,
    Heart,
    Cross,
    Book,
    Clock,
    Bell,
    Megaphone,
    Camera,
    Video,
    Picture,
    Sun,
    Moon,
    Flag,
    Lightning,
}

impl MacroSymbol {
    /// Every symbol, in the order the symbol picker shows them.
    pub const ALL: [MacroSymbol; 24] = [
        MacroSymbol::Play,
        MacroSymbol::Pause,
        MacroSymbol::Stop,
        MacroSymbol::Next,
        MacroSymbol::Back,
        MacroSymbol::Music,
        MacroSymbol::Microphone,
        MacroSymbol::Speaker,
        MacroSymbol::Mute,
        MacroSymbol::Light,
        MacroSymbol::Star,
        MacroSymbol::Heart,
        MacroSymbol::Cross,
        MacroSymbol::Book,
        MacroSymbol::Clock,
        MacroSymbol::Bell,
        MacroSymbol::Megaphone,
        MacroSymbol::Camera,
        MacroSymbol::Video,
        MacroSymbol::Picture,
        MacroSymbol::Sun,
        MacroSymbol::Moon,
        MacroSymbol::Flag,
        MacroSymbol::Lightning,
    ];

    /// Its place in [`MacroSymbol::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|symbol| *symbol == self)
            .unwrap_or_default()
    }

    /// The symbol at `index` of [`MacroSymbol::ALL`] (the default one if
    /// there is none).
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

/// A column of blocks on the Macros canvas: each block's top sits on the
/// one above. `x` and `y` are its top-left corner, in canvas units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockStack {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Its blocks, top to bottom.
    pub blocks: Vec<Block>,
}

/// A macro block (ADR-0068): what a macro does, step by step.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Block {
    /// "When this macro runs": starts a macro (a hat block, always on
    /// top). Each stack under one runs when the macro runs.
    WhenMacroRuns,
    /// "forward X slides": moves the live slide on `slides` times, as the
    /// → key does.
    Forward {
        /// How many slides (at least 1).
        slides: u32,
    },
    /// "back X slides": moves the live slide back `slides` times.
    Back {
        /// How many slides (at least 1).
        slides: u32,
    },
    /// "black screen on display X": blacks out one display.
    BlackDisplay {
        /// The display's label (as Settings → Displays lists it); empty
        /// until one is chosen.
        display: String,
    },
    /// "black screen": blacks out every display.
    Black,
    /// "clear screen on display X": brings one display back from black.
    ClearDisplay {
        /// The display's label; empty until one is chosen.
        display: String,
    },
    /// "clear screen": brings every display back from black.
    Clear,
    /// "Wait X seconds": waits before the next block.
    Wait {
        /// How long, in tenths of a second (1 to 36000).
        tenths: u32,
    },
    /// "repeat X times": runs the blocks inside it `times` times, then
    /// carries on.
    Repeat {
        /// How many times (at least 1).
        times: u32,
        /// The blocks inside, top to bottom.
        body: Vec<Block>,
    },
    /// "end macro" (ADR-0069): stops this run of the macro at once, every
    /// one of its stacks.
    EndMacro,
    /// "start macro X": starts another macro (by its id in the library),
    /// which runs on its own; this one carries on at once.
    StartMacro {
        /// Which macro; `None` until one is chosen.
        macro_id: Option<i64>,
    },
    /// "start macro X and wait for finish": starts another macro and
    /// carries on when it is done.
    StartMacroAndWait {
        /// Which macro; `None` until one is chosen.
        macro_id: Option<i64>,
    },
    /// "overlay prop X on display X": lays a prop over one display.
    ShowPropOn {
        /// Which prop (its id in the library); `None` until chosen.
        prop: Option<i64>,
        /// The display's label; empty until chosen.
        display: String,
    },
    /// "overlay prop X": lays a prop over every display.
    ShowProp {
        /// Which prop; `None` until chosen.
        prop: Option<i64>,
    },
    /// "remove prop X from display X": takes a prop off one display.
    HidePropFrom {
        /// Which prop; `None` until chosen.
        prop: Option<i64>,
        /// The display's label; empty until chosen.
        display: String,
    },
    /// "remove prop X": takes a prop off every display.
    HideProp {
        /// Which prop; `None` until chosen.
        prop: Option<i64>,
    },
    /// "remove all props": takes every prop off every display.
    HideAllProps,
    /// "forward X decks" (ADR-0070): goes to the first slide of the deck
    /// `decks` decks on from the live one in the playlist.
    ForwardDecks {
        /// How many decks (at least 1).
        decks: u32,
    },
    /// "back X decks": goes to the first slide of the deck `decks` decks
    /// before the live one.
    BackDecks {
        /// How many decks (at least 1).
        decks: u32,
    },
    /// "set display X to screen X": gives a display a screen, as Settings →
    /// Displays does (remembered).
    SetScreen {
        /// The display's label; empty until chosen.
        display: String,
        /// The screen; `None` until chosen.
        screen: Option<ScreenChoice>,
    },
    /// "set class X text boxes to Y": screens' text boxes of class `class`
    /// show `text` (until the output engine restarts).
    SetClassText {
        /// The class name.
        class: String,
        /// What they show: text, a timer, or both joined (ADR-0082).
        text: TextValue,
    },
    /// "hide class X elements": hides screens' elements of class `class`
    /// (until the output engine restarts).
    HideClass {
        /// The class name.
        class: String,
    },
    /// "show class X elements": shows them again.
    ShowClass {
        /// The class name.
        class: String,
    },
    /// A variable on its own on the canvas (ADR-0071): a display, prop or
    /// screen, waiting to be dropped into a block. It doesn't run.
    Variable(Variable),
    /// "X is Y" (or "is not") on its own on the canvas, waiting to be
    /// dropped into an "if". It doesn't run.
    Compare(Condition),
    /// "if (condition) then": runs the blocks inside it when the condition
    /// holds (an empty condition doesn't).
    If {
        /// The condition; `None` until one is dropped in.
        condition: Option<Condition>,
        /// The blocks inside, top to bottom.
        body: Vec<Block>,
    },
    /// "if (condition) then … else …": runs one stack of blocks or the
    /// other.
    IfElse {
        /// The condition; `None` until one is dropped in.
        condition: Option<Condition>,
        /// The blocks run when it holds.
        body: Vec<Block>,
        /// The blocks run when it doesn't.
        else_body: Vec<Block>,
    },
    /// "set audio output volume to X %" (ADR-0081): Settings → Audio →
    /// Audio Output's volume, kept.
    SetOutputVolume {
        /// From 0 to 100 (normal).
        percent: u32,
    },
    /// "set monitoring volume to X %": Audio Monitoring's volume, kept.
    SetMonitorVolume {
        /// From 0 to 100 (normal).
        percent: u32,
    },
    /// "set this slide's volume to X %": the live slide's sound (videos,
    /// sounds, live sound inputs) until another slide goes live.
    SetSlideVolume {
        /// From 0 to 100 (normal).
        percent: u32,
    },
    /// "create timer NAME (NAME)" (ADR-0082): names a timer of this macro.
    /// It does nothing when the macro runs; its timer's block is dragged
    /// out of it.
    CreateTimer {
        /// The timer's name.
        name: String,
    },
    /// A timer (round), by name, before it is dropped into a block.
    TimerName {
        /// The timer's name.
        name: String,
    },
    /// "join A B" (round): two texts (or timers) one after the other,
    /// before it is dropped into a block.
    Join {
        /// The first part.
        left: TextValue,
        /// The second part.
        right: TextValue,
    },
    /// "T count down for LENGTH" or "T count down until TIME", and with
    /// `keep_going`, "… and keep going" (past zero, as overtime).
    CountDown {
        /// The timer; `None` until one is dropped in.
        timer: Option<String>,
        /// As typed: a length ("1:00:00", "5:00", or minutes), or with
        /// `until` a time of day ("11:00 AM", "23:00").
        time: String,
        /// Counts down to a time of day, not for a length.
        until: bool,
        /// Keeps going past zero.
        keep_going: bool,
    },
    /// "stop timer T": back to the start, not counting.
    StopTimer {
        /// The timer.
        timer: Option<String>,
    },
    /// "pause timer T".
    PauseTimer {
        /// The timer.
        timer: Option<String>,
    },
    /// "resume timer T".
    ResumeTimer {
        /// The timer.
        timer: Option<String>,
    },
    /// "add LENGTH to timer T" (a negative length takes time off).
    AddTime {
        /// As typed, like a countdown's length ("5:00", "-1:00").
        time: String,
        /// The timer.
        timer: Option<String>,
    },
    /// "When timer T ends" (a hat block): starts the stack under it when
    /// the timer reaches zero.
    WhenTimerEnds {
        /// The timer.
        timer: Option<String>,
    },
    /// "timer T is done" or "timer T is running" (pointed), before it is
    /// dropped into an "if".
    TimerCheck(TimerCondition),
}

/// What a text place of a macro block holds (ADR-0082): typed text, a
/// timer (its time, as it counts), or two of these joined. Typed text is
/// kept as a plain string, as text was before timers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TextValue {
    /// Typed text.
    Text(String),
    /// A timer, by name.
    Timer {
        /// The timer's name.
        timer: String,
    },
    /// Two parts, one after the other.
    Join {
        /// The two parts.
        join: Box<(TextValue, TextValue)>,
    },
}

impl From<&str> for TextValue {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl Default for TextValue {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

/// "timer T is done" or "timer T is running" (ADR-0082).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimerCondition {
    /// The timer; `None` until one is dropped in.
    pub timer: Option<String>,
    /// "is running" (counting, not paused); otherwise "is done" (it
    /// reached zero).
    pub running: bool,
}

/// A variable (ADR-0071): a display, prop or screen, chosen from a menu.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Variable {
    /// A display, by label (empty: none chosen).
    Display(String),
    /// A prop, by id (`None`: none chosen).
    Prop(Option<i64>),
    /// A screen (`None`: none chosen).
    Screen(Option<ScreenChoice>),
}

/// "X is Y" or "X is not Y" (ADR-0071): what it means depends on what X
/// and Y are (a prop on a display: "is currently overlaying"; a display
/// and a screen: "is set to"; two of a kind: the same one).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Condition {
    /// The left side; `None` until a variable is dropped in.
    pub left: Option<Variable>,
    /// The right side.
    pub right: Option<Variable>,
    /// "is not".
    pub negated: bool,
    /// A timer check in place of "is" (ADR-0082): then the sides are
    /// unused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer: Option<TimerCondition>,
}

/// A screen a display can be given (ADR-0070).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScreenChoice {
    /// The default look (no screen).
    Default,
    /// A screen, by its id in the library.
    Screen(i64),
}

/// The title for a duplicate of `title`: `Title [1]`, or the next number
/// for which `taken` is false. Duplicating `Title [1]` gives `Title [2]`
/// (not `Title [1] [1]`).
pub fn duplicate_title(title: &str, taken: impl Fn(&str) -> bool) -> String {
    let title = title.trim();
    let base = match title
        .strip_suffix(']')
        .and_then(|rest| rest.rsplit_once(" ["))
    {
        Some((base, number))
            if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) =>
        {
            base
        }
        _ => title,
    };
    (1..)
        .map(|number| format!("{base} [{number}]"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| format!("{base} [1]"))
}

/// The form of a title used to decide whether two decks are the same:
/// lowercase, with runs of spaces collapsed and the ends trimmed. "Amazing
/// Grace" and " amazing   grace" give the same key.
pub fn title_key(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Gives each section name in `names` (as [`title_key`]s, in order) one of
/// [`SlideLabel::PRESET_COLORS`] in turn, on every slide of `slides` with
/// that label. A name skips a preset that a section right next to one of
/// its sections already has, as long as another preset is left, so
/// neighbors never share a color. Names later in `names` don't count as
/// neighbors yet (they have no color). Imports use this for sections that
/// have no color of their own.
pub fn assign_preset_colors(slides: &mut [Slide], names: &[String]) {
    let presets = SlideLabel::PRESET_COLORS;
    let mut next = 0;
    for (index, name) in names.iter().enumerate() {
        let neighbors = neighbor_colors(slides, name, &names[index + 1..]);
        let choice = (0..presets.len())
            .map(|step| (next + step) % presets.len())
            .find(|index| !neighbors.contains(&presets[*index]))
            .unwrap_or(next % presets.len());
        for slide in slides.iter_mut() {
            if let Some(label) = &mut slide.label
                && title_key(&label.name) == *name
            {
                label.color = presets[choice];
            }
        }
        next = choice + 1;
    }
}

/// The colors of the sections right before and after each section named
/// `name`, except sections named in `uncolored`. A slide without a label
/// separates sections, so it isn't a neighbor and neither is what comes
/// after it.
fn neighbor_colors(slides: &[Slide], name: &str, uncolored: &[String]) -> Vec<Color> {
    // Sections as (name, color), with `None` for unlabeled slides.
    let mut sections: Vec<Option<(String, Color)>> = Vec::new();
    for slide in slides {
        let section = slide
            .label
            .as_ref()
            .map(|label| (title_key(&label.name), label.color));
        let same_as_last = match (sections.last(), &section) {
            (Some(Some((last, _))), Some((current, _))) => last == current,
            _ => false,
        };
        if !same_as_last {
            sections.push(section);
        }
    }
    let mut colors = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        if section
            .as_ref()
            .is_some_and(|(section_name, _)| section_name == name)
        {
            for neighbor in [index.checked_sub(1), Some(index + 1)]
                .into_iter()
                .flatten()
            {
                if let Some(Some((neighbor_name, color))) = sections.get(neighbor)
                    && neighbor_name != name
                    && !uncolored.contains(neighbor_name)
                {
                    colors.push(*color);
                }
            }
        }
    }
    colors
}

/// Splits plain text into slides of `size`, each with one text box that
/// fills the slide (see [`TextBox::filling`]). One or more blank lines start
/// a new slide.
///
/// - A line that contains only whitespace counts as blank.
/// - Both `\n` and `\r\n` line endings are accepted (files saved on Windows).
/// - Trailing whitespace is removed from each line; leading whitespace is kept.
/// - Text with no non-blank lines gives no slides.
pub fn slides_from_text(text: &str, size: SlideSize) -> Vec<Slide> {
    let mut slides = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            if !current.is_empty() {
                slides.push(Slide::from_text(std::mem::take(&mut current), size));
            }
            continue;
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
    }
    if !current.is_empty() {
        slides.push(Slide::from_text(current, size));
    }
    slides
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold(start: usize, end: usize) -> TextSpan {
        TextSpan {
            start,
            end,
            weight: Some(700),
            ..TextSpan::default()
        }
    }

    #[test]
    fn a_text_box_splits_and_joins_with_its_styling() {
        let size = SlideSize::default();
        let mut text_box = TextBox::filling(size, "Amazing grace\nHow sweet");
        // "grace" and "How" are bold.
        text_box.spans = vec![bold(8, 13), bold(14, 17)];
        let after = text_box.clone().split_off(14);
        let mut before = text_box.clone();
        before.split_off(14);
        assert_eq!(before.text, "Amazing grace\n");
        assert_eq!(before.spans, [bold(8, 13)]);
        assert_eq!(after.text, "How sweet");
        assert_eq!(after.spans, [bold(0, 3)]);
        // A split inside a styled part splits it too.
        let mut middle = text_box.clone();
        let rest = middle.split_off(10);
        assert_eq!(middle.spans, [bold(8, 10)]);
        assert_eq!(rest.spans[0], bold(0, 3));
        // Joined again, on a new line.
        let mut joined = TextBox::filling(size, "Amazing grace");
        joined.spans = vec![bold(8, 13)];
        joined.append(&after);
        assert_eq!(joined.text, "Amazing grace\nHow sweet");
        assert_eq!(joined.spans, [bold(8, 13), bold(14, 17)]);
        // Past the end, or inside a character: the nearest boundary.
        let mut accented = TextBox::filling(size, "é");
        assert_eq!(accented.split_off(1).text, "é");
        assert_eq!(accented.text, "");
    }

    #[test]
    fn every_macro_symbol_has_its_own_number() {
        for (index, symbol) in MacroSymbol::ALL.into_iter().enumerate() {
            assert_eq!(symbol.index(), index);
            assert_eq!(MacroSymbol::from_index(index), symbol);
        }
        assert_eq!(MacroSymbol::from_index(999), MacroSymbol::default());
    }

    #[test]
    fn a_slide_splits_and_merges_keeping_its_look() {
        let size = SlideSize::default();
        let mut slide = Slide::from_text("One\nTwo", size);
        slide.label = Some(SlideLabel {
            name: "Verse 1".into(),
            color: Color::WHITE,
        });
        slide
            .elements
            .insert(0, Element::Rectangle(Rectangle::new_on(size)));
        let next = slide.split_at(1, 4).expect("a text box");
        assert_eq!(slide.text(), "One");
        assert_eq!(next.text(), "Two");
        assert_eq!(next.elements.len(), 2, "the same look");
        assert!(next.label.is_none(), "the section carries on");
        assert!(slide.split_at(0, 0).is_none(), "not a text box");
        // At the end of a line (before its break): the break goes too.
        let mut lines = Slide::from_text("One\nTwo", size);
        let rest = lines.split_at(0, 3).expect("a text box");
        assert_eq!((lines.text(), rest.text()), ("One".into(), "Two".into()));
        // Merged back.
        let mut first = Slide::from_text("One", size);
        assert!(first.merge(&next, 0));
        assert_eq!(first.text(), "One\nTwo");
        // Extra boxes of the next slide go into the last one.
        let mut two_boxes = Slide::from_text("A", size);
        two_boxes
            .elements
            .push(Element::Text(TextBox::filling(size, "B")));
        let mut one_box = Slide::from_text("X", size);
        assert!(one_box.merge(&two_boxes, 0));
        assert_eq!(one_box.text(), "X\nA\nB");
        // A split copies the other boxes: joining back doesn't double them.
        let mut lyrics = Slide::from_text("One\nTwo", size);
        lyrics
            .elements
            .push(Element::Text(TextBox::filling(size, "bob")));
        let after = lyrics.split_at(0, 4).expect("a text box");
        assert!(lyrics.clone().merge(&after, 0));
        let mut joined = lyrics.clone();
        joined.merge(&after, 0);
        assert_eq!(joined.text(), "One\nTwo\nbob");
        // Joined from the second box: the first ones stay as they are when
        // the same, and the second box joins even with the same text.
        let mut from_second = lyrics.clone();
        let mut same_first = after.clone();
        if let Some(Element::Text(text_box)) = same_first.elements.first_mut() {
            text_box.set_text("One".into());
        }
        if let Some(Element::Text(text_box)) = from_second.elements.first_mut() {
            text_box.set_text("One".into());
        }
        assert!(from_second.merge(&same_first, 1));
        assert_eq!(from_second.text(), "One\nbob\nbob");
        // The box joined from always joins, even with the same text.
        let mut repeated = Slide::from_text("Hallelujah", size);
        assert!(repeated.merge(&Slide::from_text("Hallelujah", size), 0));
        assert_eq!(repeated.text(), "Hallelujah\nHallelujah");
        // Nothing to put text into: no merge.
        let mut blank = Slide::default();
        assert!(!blank.merge(&Slide::from_text("Lost", size), 0));
        assert!(blank.merge(&Slide::default(), 0));
    }

    /// A theme with a picture-like rectangle and an import box (the
    /// second element) holding `lines` lines.
    fn theme_with_import_box(lines: u32) -> Design {
        let size = SlideSize::default();
        let mut theme = Design::new("Worship");
        theme
            .slide
            .elements
            .push(Element::Rectangle(Rectangle::new_on(size)));
        let mut text_box = TextBox::filling(size, "Sample lyrics");
        text_box.style.color = Color::rgb(0xFF, 0xD7, 0x00);
        text_box.spans.push(TextSpan {
            start: 0,
            end: 6,
            italic: Some(true),
            ..Default::default()
        });
        text_box.import_lines = Some(lines);
        theme.slide.elements.push(Element::Text(text_box));
        theme
    }

    #[test]
    fn an_import_box_shows_text_once_per_line() {
        let mut text_box = TextBox::filling(SlideSize::default(), "Hello");
        text_box.spans.push(TextSpan {
            start: 0,
            end: 5,
            weight: Some(700),
            ..Default::default()
        });
        text_box.set_import_lines(Some(3));
        assert_eq!(text_box.text, "Text\nText\nText");
        assert!(text_box.spans.is_empty());
        text_box.set_import_lines(Some(1));
        assert_eq!(text_box.text, "Text");
        text_box.set_import_lines(None);
        assert_eq!(text_box.import_lines, None);
        assert_eq!(text_box.text, "Text", "kept, to edit freely");
    }

    #[test]
    fn a_theme_applied_to_a_slide_keeps_only_its_words() {
        let theme = theme_with_import_box(2);
        let mut slide = Slide::from_text("Line one\nLine two", SlideSize::default());
        slide
            .elements
            .push(Element::Ellipse(Ellipse::new_on(SlideSize::default())));
        slide.label = Some(SlideLabel {
            name: "Chorus".into(),
            color: SlideLabel::DEFAULT_COLOR,
        });
        slide.disabled = true;
        let themed = theme
            .applied_to(&slide, SlideSize::default())
            .expect("themed");
        assert_eq!(themed.text(), "Line one\nLine two");
        assert!(
            !themed
                .elements
                .iter()
                .any(|element| matches!(element, Element::Ellipse(_))),
            "the slide's other elements are gone"
        );
        assert!(
            matches!(themed.elements[0], Element::Rectangle(_)),
            "the theme's are there"
        );
        assert_eq!(themed.label, slide.label);
        assert!(themed.disabled);
        // A 4:3 deck: the 16:9 theme is scaled to fit.
        let standard = theme
            .applied_to(&slide, SlideSize::STANDARD)
            .expect("themed");
        assert_eq!(standard.elements[0].frame().width, 1440 * 2 / 5);
    }

    #[test]
    fn a_screen_shows_the_live_slide_with_its_own_elements_on_top() {
        let size = SlideSize::default();
        let slides: Vec<Slide> = ["One\nlines", "Two", "Off", "Four"]
            .iter()
            .map(|text| {
                let mut slide = Slide::from_text(*text, size);
                slide
                    .elements
                    .push(Element::Rectangle(Rectangle::new_on(size)));
                slide
            })
            .collect();
        let mut slides = slides;
        slides[2].disabled = true;
        let mut screen = Design::new("Back");
        for source in [
            TextSource::PreviousSlide,
            TextSource::CurrentSlide,
            TextSource::NextSlide,
        ] {
            let mut text_box = TextBox::filling(size, "typed");
            text_box.text_source = Some(source);
            screen.slide.elements.push(Element::Text(text_box));
        }
        // Shown: the live slide's two elements, then the screen's three.
        let view = screen.screen_view(&slides, 1, size);
        assert_eq!(view.elements.len(), 5);
        let texts: Vec<&str> = view
            .text_boxes()
            .map(|text_box| text_box.text.as_str())
            .collect();
        assert_eq!(
            texts,
            ["Two", "One\nlines", "Two", "Four"],
            "next skips the disabled slide"
        );
        // Hidden: only the screen's elements; no slide before the first.
        screen.hide_slide = true;
        let view = screen.screen_view(&slides, 0, size);
        let texts: Vec<&str> = view
            .text_boxes()
            .map(|text_box| text_box.text.as_str())
            .collect();
        assert_eq!(texts, ["", "One\nlines", "Two"]);
        assert!(
            view.text_boxes()
                .all(|text_box| text_box.text_source.is_none())
        );
        // Only some kinds hidden (ADR-0072): the slide's text stays.
        screen.hidden_kinds = HiddenKinds {
            text: false,
            ..HiddenKinds::ALL
        };
        let view = screen.screen_view(&slides, 0, size);
        let texts: Vec<&str> = view
            .text_boxes()
            .map(|text_box| text_box.text.as_str())
            .collect();
        assert_eq!(texts, ["One\nlines", "", "One\nlines", "Two"]);
        assert_eq!(
            HiddenKinds::from_bits(HiddenKinds::ALL.bits()),
            HiddenKinds::ALL
        );
        assert_eq!(HiddenKinds::from_bits(0b1010).bits(), 0b1010);
    }

    #[test]
    fn skips_leave_parts_out() {
        let skip = |start_ms, end_ms| VideoSkip { start_ms, end_ms };
        assert_eq!(play_parts(0, None, &[]), [(0, None)]);
        assert_eq!(
            play_parts(
                1_000,
                Some(9_000),
                &[skip(6_000, 7_000), skip(2_000, 3_000)]
            ),
            [
                (1_000, Some(2_000)),
                (3_000, Some(6_000)),
                (7_000, Some(9_000))
            ],
            "sorted"
        );
        assert_eq!(
            play_parts(2_000, None, &[skip(0, 3_000), skip(8_000, 20_000)]),
            [(3_000, Some(8_000)), (20_000, None)],
            "a skip over the start moves it; one to the video's end can't be known"
        );
        assert_eq!(
            play_parts(0, Some(5_000), &[skip(4_000, 6_000), skip(5_500, 7_000)]),
            [(0, Some(4_000))],
            "a skip over the end ends it; skips after it are ignored"
        );
        assert_eq!(
            play_parts(0, Some(5_000), &[skip(1_000, 3_000), skip(2_000, 4_000)]),
            [(0, Some(1_000)), (4_000, Some(5_000))],
            "overlapping skips join"
        );
        assert_eq!(play_parts(1_000, Some(2_000), &[skip(0, 3_000)]), []);
    }

    fn id_for_brightness() -> MediaId {
        MediaId::from_hex(&"9a".repeat(16)).expect("hex")
    }

    #[test]
    fn video_names_match_picture_names_and_are_listed_once() {
        let mut hasher = MediaHasher::default();
        hasher.update(b"some ");
        hasher.update(b"video bytes");
        let id = hasher.finish();
        assert_eq!(id.as_str(), ImageId::of(b"some video bytes").as_str());
        assert_eq!(MediaId::from_hex(id.as_str()), Some(id.clone()));
        let size = SlideSize::default();
        let mut slide = Slide::default();
        for _ in 0..2 {
            slide.elements.push(Element::Video(VideoBox::new_on(
                size,
                id.clone(),
                1920,
                1080,
            )));
        }
        assert_eq!(media_used([&slide]), [id]);
        let mut video = VideoBox::new_on(size, id_for_brightness(), 1920, 1080);
        assert_eq!(video.brightness_factor(), 1.0, "50% is as recorded");
        video.brightness = 0;
        assert_eq!(video.brightness_factor(), 0.0);
        video.brightness = 100;
        assert_eq!(video.brightness_factor(), 2.0);
        assert_eq!((video.start_ms, video.end_ms), (0, None), "plays it all");
        assert_eq!(video.play_parts(), [(0, None)]);
        // A sound (ADR-0055): a fixed-size icon, listed with the videos.
        let audio = AudioBox::new_on(size, id_for_brightness());
        assert_eq!(
            (audio.frame.width, audio.frame.height),
            (AudioBox::ICON_SIZE, AudioBox::ICON_SIZE)
        );
        assert_eq!(audio.volume_factor(), 1.0);
        let mut with_audio = Slide::default();
        with_audio.elements.push(Element::Audio(audio.clone()));
        assert_eq!(
            media_used([&with_audio]),
            std::slice::from_ref(&audio.media)
        );
        assert!(
            videos_used([&with_audio]).is_empty(),
            "a sound isn't a video"
        );
        let scaled = Element::Audio(audio.clone()).scaled(2.0, 2.0, 2.0);
        assert_eq!(
            (scaled.frame().width, scaled.frame().x),
            (AudioBox::ICON_SIZE, audio.frame.x * 2),
            "the icon moves but keeps its size"
        );
        assert_eq!(video.volume_factor(), 1.0, "as recorded");
        video.volume = 0;
        assert_eq!(video.volume_factor(), 0.0);
        video.volume = 100;
        assert_eq!(video.volume_factor(), 2.0);
        assert!(images_used([&slide]).is_empty());
    }

    #[test]
    fn a_theme_finds_its_import_box() {
        assert_eq!(theme_with_import_box(3).import_box(), Some((1, 3)));
        assert_eq!(Design::new("Empty").import_box(), None);
    }

    #[test]
    fn imported_text_takes_the_import_box_style() {
        let theme = theme_with_import_box(2);
        let slide = theme
            .slide_with_text("Amazing grace\nHow sweet the sound")
            .expect("has an import box");
        assert_eq!(slide.elements.len(), 2, "the rest of the theme is kept");
        let Element::Text(text_box) = &slide.elements[1] else {
            panic!("the import box is a text box");
        };
        assert_eq!(text_box.text, "Amazing grace\nHow sweet the sound");
        assert_eq!(text_box.style.color, Color::rgb(0xFF, 0xD7, 0x00));
        assert!(
            text_box.spans.is_empty(),
            "the sample's styled parts are gone"
        );
        assert_eq!(text_box.import_lines, None, "slides aren't import boxes");
        assert_eq!(Design::new("Empty").slide_with_text("words"), None);
    }

    fn texts(input: &str) -> Vec<String> {
        slides_from_text(input, SlideSize::default())
            .into_iter()
            .map(|slide| slide.text())
            .collect()
    }

    #[test]
    fn blank_line_separates_slides() {
        assert_eq!(
            texts("Amazing grace\nHow sweet the sound\n\nThat saved a wretch\nLike me"),
            [
                "Amazing grace\nHow sweet the sound",
                "That saved a wretch\nLike me"
            ]
        );
    }

    #[test]
    fn several_blank_lines_count_as_one_break() {
        assert_eq!(texts("One\n\n\n\nTwo"), ["One", "Two"]);
    }

    #[test]
    fn whitespace_only_lines_are_blank() {
        assert_eq!(texts("One\n   \t\nTwo"), ["One", "Two"]);
    }

    #[test]
    fn windows_line_endings_are_accepted() {
        assert_eq!(texts("A\r\nB\r\n\r\nC\r\n"), ["A\nB", "C"]);
    }

    #[test]
    fn leading_and_trailing_blank_lines_are_ignored() {
        assert_eq!(texts("\n\n  \nOnly slide\n\n\n"), ["Only slide"]);
    }

    #[test]
    fn trailing_whitespace_is_trimmed_but_indentation_kept() {
        assert_eq!(texts("  indented   \nnext  "), ["  indented\nnext"]);
    }

    #[test]
    fn presentation_counts_slides_across_items_in_order() {
        let size = SlideSize::default();
        let presentation = Presentation {
            items: vec![
                Item::deck("Welcome", size, vec![Slide::from_text("Hello", size)]),
                Item::divider("Sermon", Color::rgb(0x3B, 0x6B, 0xFF)),
                Item::deck(
                    "Amazing Grace",
                    SlideSize::STANDARD,
                    slides_from_text("Verse 1\n\nVerse 2", SlideSize::STANDARD),
                ),
            ],
        };
        assert_eq!(presentation.slide_count(), 3);
        let texts: Vec<String> = presentation.slides().map(Slide::text).collect();
        assert_eq!(texts, ["Hello", "Verse 1", "Verse 2"]);
        let sizes: Vec<SlideSize> = presentation
            .slides_with_decks()
            .map(|(_, deck)| deck.slide_size)
            .collect();
        assert_eq!(sizes, [size, SlideSize::STANDARD, SlideSize::STANDARD]);
        assert_eq!(Presentation::default().slide_count(), 0);
    }

    #[test]
    fn sections_start_where_the_label_changes() {
        let size = SlideSize::default();
        let labeled = |name: &str| Slide {
            label: Some(SlideLabel {
                name: name.into(),
                color: SlideLabel::DEFAULT_COLOR,
            }),
            ..Slide::blank(size)
        };
        let slides = [
            Slide::blank(size),
            labeled("Verse 1"),
            labeled("Verse 1"),
            labeled("Chorus"),
            Slide::blank(size),
            labeled("Chorus"),
        ];
        assert_eq!(
            section_starts(&slides),
            [false, true, false, true, false, true]
        );
        // Same name, different color: a new section.
        let mut recolored = labeled("Verse 1");
        recolored.label.as_mut().expect("labeled").color = Color::WHITE;
        assert_eq!(
            section_starts(&[labeled("Verse 1"), recolored]),
            [true, true]
        );
        assert!(section_starts(&[]).is_empty());
    }

    #[test]
    fn scaling_keeps_the_label() {
        let mut slide = Slide::blank(SlideSize::WIDESCREEN);
        slide.label = Some(SlideLabel {
            name: "Bridge".into(),
            color: Color::BLACK,
        });
        let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
        assert_eq!(scaled.label, slide.label);
    }

    #[test]
    fn duplicates_are_numbered() {
        let taken = ["Grace", "Grace [1]", "Grace [2]"];
        let is_taken = |title: &str| taken.contains(&title);
        assert_eq!(duplicate_title("Hymn", is_taken), "Hymn [1]");
        assert_eq!(duplicate_title("Grace", is_taken), "Grace [3]");
        assert_eq!(duplicate_title("Grace [1]", is_taken), "Grace [3]");
        assert_eq!(duplicate_title("Grace [x]", is_taken), "Grace [x] [1]");
        assert_eq!(duplicate_title("  Psalm 23  ", |_| false), "Psalm 23 [1]");
    }

    #[test]
    fn title_keys_ignore_case_and_extra_spaces() {
        assert_eq!(title_key("Amazing Grace"), "amazing grace");
        assert_eq!(title_key("  amazing\t  GRACE "), "amazing grace");
        assert_ne!(title_key("Amazing Grace"), title_key("Amazing Grace (2)"));
    }

    #[test]
    fn a_library_deck_becomes_an_item_with_its_size_and_fade() {
        let size = SlideSize::STANDARD;
        let deck = LibraryDeck {
            title: "Deck".into(),
            category: Some("Hymns".into()),
            slide_size: size,
            slides: vec![Slide::from_text("Line", size)],
            fade_ms: Some(1200),
            info: DeckInfo {
                author: "Author".into(),
                copyright: String::new(),
                ccli_number: Some(1),
            },
        };
        let item = deck.to_item();
        assert_eq!(item.slide_size, size);
        assert_eq!(item.fade(), 1200);
        assert_eq!(item.title, "Deck");
        let back = LibraryDeck::from_item(&item).expect("a deck");
        assert_eq!(back.category, None);
        assert_eq!(back.slides, deck.slides);
        assert_eq!(back.fade_ms, Some(1200));
        assert_eq!(back.info, deck.info);
        assert!(LibraryDeck::from_item(&Item::divider("x", Color::WHITE)).is_none());
    }

    #[test]
    fn fades_default_and_are_limited() {
        let mut item = Item::deck("Deck", SlideSize::default(), Vec::new());
        assert_eq!(item.fade(), DEFAULT_FADE_MS);
        item.fade_ms = Some(99_999);
        assert_eq!(item.fade(), MAX_FADE_MS);
    }

    #[test]
    fn all_caps_shows_capitals_and_keeps_the_typed_text() {
        let mut text_box = TextBox::filling(SlideSize::default(), "Amazing grace");
        assert_eq!(text_box.shown_text(), "Amazing grace");
        text_box.style.all_caps = true;
        assert_eq!(text_box.shown_text(), "AMAZING GRACE");
        assert_eq!(text_box.text, "Amazing grace");
    }

    #[test]
    fn every_element_has_an_outline() {
        let size = SlideSize::default();
        let mut text = Element::Text(TextBox::filling(size, "x"));
        assert_eq!(text.outline().fill, Color::transparent());
        let outline = Outline {
            fill: Color::rgb(1, 2, 3),
            stroke_width: 4,
            stroke_style: StrokeStyle::Dotted,
            stroke_color: Color::BLACK,
            corner_radius: 9,
        };
        text.set_outline(outline);
        assert_eq!(text.outline(), outline);
        let mut rectangle = Element::Rectangle(Rectangle::new_on(size));
        rectangle.set_outline(outline);
        assert_eq!(rectangle.outline(), outline);
    }

    #[test]
    fn older_saved_text_boxes_still_load() {
        // A text box as stored before backgrounds and all caps existed.
        let json = r#"{"frame":{"x":0,"y":0,"width":10,"height":10},"text":"Hi","style":{"font_family":"Noto Sans","font_size":40,"autosize":false,"weight":400,"italic":false,"underline":false,"strikethrough":false,"color":{"red":255,"green":255,"blue":255,"alpha":255},"alignment":"Center"}}"#;
        let text_box: TextBox = serde_json::from_str(json).expect("loads");
        assert!(!text_box.style.all_caps);
        assert_eq!(text_box.fill, Color::transparent());
        assert_eq!(text_box.stroke_width, 0);
    }

    #[test]
    fn empty_text_gives_no_slides() {
        assert!(slides_from_text("", SlideSize::default()).is_empty());
        assert!(slides_from_text("\n \n\t\n", SlideSize::default()).is_empty());
    }

    #[test]
    fn a_text_slide_fills_the_slide_inside_the_margin() {
        let slide = Slide::from_text("Hi", SlideSize::WIDESCREEN);
        let text_box = slide.text_boxes().next().expect("one box");
        assert_eq!(
            text_box.frame,
            Frame {
                x: 96,
                y: 54,
                width: 1728,
                height: 972,
                rotation: 0
            }
        );
        assert_eq!(text_box.style.font_size, 108);
        assert_eq!(text_box.style.font_family, DEFAULT_FONT_FAMILY);
        assert!(!text_box.style.autosize);
        assert_eq!(text_box.style.color, Color::WHITE);
        assert_eq!(text_box.style.alignment, TextAlignment::Center);
    }

    #[test]
    fn scaling_stretches_boxes_and_keeps_text_fitting() {
        let slide = Slide::from_text("Hi", SlideSize::WIDESCREEN);
        let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
        let text_box = scaled.text_boxes().next().expect("one box");
        assert_eq!(
            text_box.frame,
            Frame {
                x: 72,
                y: 54,
                width: 1296,
                height: 972,
                rotation: 0
            }
        );
        // 1440/1920 = 0.75 is the smaller stretch.
        assert_eq!(text_box.style.font_size, 81);
        assert_eq!(
            slide.scaled(SlideSize::WIDESCREEN, SlideSize::WIDESCREEN),
            slide
        );
    }

    #[test]
    fn slide_text_joins_boxes() {
        let size = SlideSize::default();
        let mut slide = Slide::from_text("One", size);
        slide
            .elements
            .push(Element::Rectangle(Rectangle::new_on(size)));
        slide
            .elements
            .push(Element::Text(TextBox::filling(size, "")));
        slide
            .elements
            .push(Element::Text(TextBox::filling(size, "Two")));
        assert_eq!(slide.text(), "One\nTwo");
    }

    #[test]
    fn colors_read_and_write_hex() {
        assert_eq!(Color::rgb(0x3B, 0x6B, 0xFF).to_hex(), "#3B6BFF");
        assert_eq!(Color::rgba(0x3B, 0x6B, 0xFF, 0x80).to_hex(), "#3B6BFF80");
        assert_eq!(
            Color::from_hex(" #3b6bff "),
            Some(Color::rgb(0x3B, 0x6B, 0xFF))
        );
        assert_eq!(
            Color::from_hex("3b6bff80"),
            Some(Color::rgba(0x3B, 0x6B, 0xFF, 0x80))
        );
        assert_eq!(Color::from_hex("FFFFFF"), Some(Color::WHITE));
        assert_eq!(Color::from_hex("#FFF"), None);
        assert_eq!(Color::from_hex("#FFFFFFF"), None);
        assert_eq!(Color::from_hex("#GGGGGG"), None);
        assert_eq!(Color::from_hex("#ÄÄÄ"), None);
    }

    #[test]
    fn scaling_shrinks_outlines_and_corners_too() {
        let mut rectangle = Rectangle::new_on(SlideSize::WIDESCREEN);
        rectangle.stroke_width = 10;
        rectangle.corner_radius = 40;
        let slide = Slide {
            elements: vec![Element::Rectangle(rectangle)],
            ..Slide::default()
        };
        let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
        let Element::Rectangle(scaled) = &scaled.elements[0] else {
            panic!("still a rectangle");
        };
        assert_eq!((scaled.stroke_width, scaled.corner_radius), (8, 30));
        assert_eq!(scaled.frame.width, 576);
    }

    fn spanned(text: &str, spans: &[(usize, usize)]) -> TextBox {
        let mut text_box = TextBox::filling(SlideSize::default(), text);
        text_box.spans = spans
            .iter()
            .map(|(start, end)| TextSpan {
                start: *start,
                end: *end,
                font_size: Some(20),
                ..Default::default()
            })
            .collect();
        text_box
    }

    fn ranges(text_box: &TextBox) -> Vec<(usize, usize, bool)> {
        text_box
            .pieces()
            .into_iter()
            .map(|(range, span)| (range.start, range.end, span.is_some()))
            .collect()
    }

    #[test]
    fn pieces_cover_the_text_and_skip_broken_spans() {
        // "Title\nby Author": the author line is a span.
        let text_box = spanned("Title\nby Author", &[(6, 15)]);
        assert_eq!(ranges(&text_box), [(0, 6, false), (6, 15, true)]);
        // "é" is two bytes (3..5). Overlapping, empty, out-of-order and
        // past-the-end spans are skipped, and so is one that starts inside
        // a character.
        let text_box = spanned("Café au lait", &[(0, 5), (2, 6), (7, 7), (4, 5), (8, 99)]);
        assert_eq!(ranges(&text_box), [(0, 5, true), (5, 13, false)]);
        let text_box = spanned("Café au lait", &[(4, 9)]);
        assert_eq!(ranges(&text_box), [(0, 13, false)]);
        assert_eq!(ranges(&spanned("", &[])), [(0, 0, false)]);
    }

    #[test]
    fn spans_move_with_typed_text() {
        let mut text_box = spanned("Title\nby Author", &[(6, 15)]);
        // Typed before the span: it shifts.
        text_box.set_text("The Title\nby Author".into());
        assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (10, 19));
        // Typed inside it: it grows.
        text_box.set_text("The Title\nby The Author".into());
        assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (10, 23));
        // Typed right at its end: it grows too, as in a word processor.
        text_box.set_text("The Title\nby The Author!".into());
        assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (10, 24));
        // All its text deleted (the "!" joined it above): it goes.
        text_box.set_text("The Title\n".into());
        assert!(text_box.spans.is_empty());
    }

    #[test]
    fn restyling_the_box_clears_that_setting_from_its_spans() {
        let mut text_box = spanned("Title\nby Author", &[(6, 15)]);
        text_box.spans[0].italic = Some(true);
        text_box.clear_spans(|span| span.font_size = None);
        assert_eq!(text_box.spans.len(), 1, "still italic");
        text_box.clear_spans(|span| span.italic = None);
        assert!(text_box.spans.is_empty());
    }

    #[test]
    fn span_sizes_scale_with_the_slide() {
        let slide = Slide {
            elements: vec![Element::Text(spanned("Title\nby Author", &[(6, 15)]))],
            ..Slide::default()
        };
        let scaled = slide.scaled(
            SlideSize::WIDESCREEN,
            SlideSize {
                width: SlideSize::WIDESCREEN.width / 2,
                height: SlideSize::WIDESCREEN.height / 2,
            },
        );
        let Element::Text(text_box) = &scaled.elements[0] else {
            panic!("a text box");
        };
        assert_eq!(text_box.spans[0].font_size, Some(10));
    }

    #[test]
    fn a_range_can_be_styled_on_its_own() {
        let mut text_box = TextBox::filling(SlideSize::default(), "Make this bold please");
        text_box.style_range(5..9, |span, _| span.weight = Some(700));
        assert_eq!(text_box.spans.len(), 1);
        assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (5, 9));
        assert_eq!(text_box.style_at(6).weight, 700);
        assert_eq!(text_box.style_at(2).weight, 400);
        // Overlapping a styled part splits it; joining looks the same again.
        text_box.style_range(7..14, |span, _| span.italic = Some(true));
        assert_eq!(
            text_box
                .spans
                .iter()
                .map(|span| (span.start, span.end))
                .collect::<Vec<_>>(),
            [(5, 7), (7, 9), (9, 14)]
        );
        // Back to the box's style: the parts are tidied away.
        text_box.style_range(0..21, |span, style| {
            span.weight = Some(style.weight);
            span.italic = Some(style.italic);
        });
        assert!(text_box.spans.is_empty());
    }

    #[test]
    fn neighbors_that_look_the_same_are_joined() {
        let mut text_box = TextBox::filling(SlideSize::default(), "one two three");
        text_box.style_range(0..3, |span, _| span.font_size = Some(30));
        text_box.style_range(3..7, |span, _| span.font_size = Some(30));
        assert_eq!(text_box.spans.len(), 1);
        assert_eq!((text_box.spans[0].start, text_box.spans[0].end), (0, 7));
        // "é" is bytes 3..5: a start inside it moves to its start.
        let mut accented = TextBox::filling(SlideSize::default(), "Café");
        accented.style_range(4..5, |span, _| span.italic = Some(true));
        assert_eq!((accented.spans[0].start, accented.spans[0].end), (3, 5));
        assert!(
            accented.style_at(5).italic,
            "the end has the last letter's style"
        );
    }

    #[test]
    fn the_styles_in_a_range_tell_where_settings_differ() {
        let mut text_box = TextBox::filling(SlideSize::default(), "Title\nby Author");
        text_box.style_range(6..15, |span, _| span.font_size = Some(30));
        let sizes = |range| {
            text_box
                .styles_in(range)
                .iter()
                .map(|style| style.font_size)
                .collect::<Vec<_>>()
        };
        let base = text_box.style.font_size;
        assert_eq!(sizes(0..15), [base, 30], "the whole box has two sizes");
        assert_eq!(sizes(0..3), [base]);
        assert_eq!(sizes(7..9), [30]);
        assert_eq!(sizes(8..8), [30], "an empty range: the style there");
    }

    #[test]
    fn image_names_are_fingerprints_of_their_bytes() {
        let name = ImageId::of(b"a picture");
        assert_eq!(name, ImageId::of(b"a picture"));
        assert_ne!(name, ImageId::of(b"another picture"));
        assert_eq!(name.as_str().len(), 32);
        assert_eq!(ImageId::from_hex(name.as_str()), Some(name.clone()));
        assert_eq!(ImageId::from_hex("not a name"), None);
        // The fingerprint never changes between versions (names are saved).
        assert_eq!(
            ImageId::of(b"").as_str(),
            "6c62272e07bb014262b821756295c58d"
        );
    }

    #[test]
    fn new_pictures_fit_the_slide_and_keep_their_shape() {
        let size = SlideSize::WIDESCREEN;
        let image = ImageBox::new_on(size, ImageId::of(b"x"), 580, 580);
        assert_eq!(image.frame.width, image.frame.height, "square stays square");
        assert_eq!(image.frame.height, 648, "60% of the slide's height");
        let wide = ImageBox::new_on(size, ImageId::of(b"x"), 4000, 1000);
        assert_eq!(wide.frame.width, 1152, "60% of the slide's width");
        assert_eq!(wide.frame.height, 288);
    }

    #[test]
    fn the_pictures_used_are_listed_once() {
        let picture = |name: &[u8]| {
            Element::Image(ImageBox::new_on(
                SlideSize::default(),
                ImageId::of(name),
                10,
                10,
            ))
        };
        let slides = [
            Slide {
                elements: vec![picture(b"a"), picture(b"b")],
                ..Slide::default()
            },
            Slide {
                elements: vec![picture(b"a")],
                ..Slide::default()
            },
        ];
        assert_eq!(images_used(&slides), [ImageId::of(b"a"), ImageId::of(b"b")]);
    }

    #[test]
    fn live_input_counts_as_a_video_and_scales_like_one() {
        let size = SlideSize::STANDARD;
        let mut live = LiveInputBox::new_on(size);
        live.stroke_width = 10;
        live.kind = LiveKind::Video;
        let element = Element::LiveInput(live.clone());
        assert!(HiddenKinds::ALL.hides(&element));
        assert!(!element.is_icon());
        live.kind = LiveKind::Audio;
        let sound = Element::LiveInput(live.clone());
        assert!(!HiddenKinds::ALL.hides(&sound), "sound isn't drawn");
        assert!(sound.is_icon());
        assert_eq!(sound.shown_frame().width, AudioBox::ICON_SIZE);
        live.kind = LiveKind::Video;
        assert!(
            !HiddenKinds {
                videos: false,
                ..HiddenKinds::ALL
            }
            .hides(&element)
        );
        let scaled = element.scaled(0.5, 0.5, 0.5);
        assert_eq!(scaled.frame().width, live.frame.width / 2);
        assert_eq!(scaled.outline().stroke_width, 5);
        assert_eq!(live.volume_factor(), 1.0, "50% is as it comes in");
        assert!(element.media().is_none(), "nothing stored to carry");
    }

    #[test]
    fn cropping_shrinks_the_box_and_the_picture_stays() {
        let frame = Frame {
            x: 100,
            y: 50,
            width: 1000,
            height: 500,
            rotation: 0,
        };
        // A tenth off the left and a fifth off the bottom.
        let crop = Crop {
            left: 1000,
            bottom: 2000,
            ..Crop::NONE
        };
        let cropped = Crop::NONE.reframe(frame, crop);
        assert_eq!(
            cropped,
            Frame {
                x: 200,
                y: 50,
                width: 900,
                height: 400,
                rotation: 0
            }
        );
        // The whole picture is where it was.
        assert_eq!(
            crop.whole(cropped).map(f64::round),
            [100.0, 50.0, 1000.0, 500.0]
        );
        // Taking the crop off gives the box back.
        assert_eq!(crop.reframe(cropped, Crop::NONE), frame);
    }

    #[test]
    fn a_turned_picture_stays_put_while_cropped() {
        let frame = Frame {
            x: 0,
            y: 0,
            width: 1000,
            height: 1000,
            rotation: 90,
        };
        // Cutting the left half of a picture turned a quarter clockwise:
        // its left is now at the top, so the box's center moves down.
        let cropped = Crop::NONE.reframe(
            frame,
            Crop {
                left: 5000,
                ..Crop::NONE
            },
        );
        assert_eq!((cropped.width, cropped.height), (500, 1000));
        let center = (
            cropped.x + cropped.width as i32 / 2,
            cropped.y + cropped.height as i32 / 2,
        );
        assert_eq!(center, (500, 750));
    }

    #[test]
    fn at_least_a_little_is_left_after_cropping() {
        let crop = Crop {
            left: 8000,
            right: 8000,
            top: 20_000,
            bottom: 0,
        }
        .clamped();
        assert_eq!(crop.left + crop.right, Crop::WHOLE - Crop::LEAST_LEFT);
        assert_eq!(crop.top, Crop::WHOLE - Crop::LEAST_LEFT);
        let mut element = Element::Image(ImageBox::new_on(
            SlideSize::STANDARD,
            ImageId(String::new()),
            16,
            9,
        ));
        element.set_crop(Crop {
            top: 5000,
            ..Crop::NONE
        });
        assert_eq!(element.crop().map(|crop| crop.top), Some(5000));
        assert!(
            Element::Text(TextBox::filling(SlideSize::STANDARD, ""))
                .crop()
                .is_none()
        );
    }

    #[test]
    fn class_text_reads_old_plain_text_and_keeps_timers_and_joins() {
        let old: Block =
            serde_json::from_str(r#"{"SetClassText":{"class":"title","text":"Welcome"}}"#)
                .expect("plain text, as saved before timers");
        assert_eq!(
            old,
            Block::SetClassText {
                class: "title".into(),
                text: TextValue::Text("Welcome".into())
            }
        );
        let joined = Block::SetClassText {
            class: "clock".into(),
            text: TextValue::Join {
                join: Box::new((
                    TextValue::Text("Starts in ".into()),
                    TextValue::Timer {
                        timer: "service".into(),
                    },
                )),
            },
        };
        let saved = serde_json::to_string(&joined).expect("saves");
        assert_eq!(
            serde_json::from_str::<Block>(&saved).expect("reads"),
            joined
        );
        // An "is" condition saved before timers reads with no timer check.
        let condition: Condition =
            serde_json::from_str(r#"{"left":null,"right":null,"negated":false}"#).expect("reads");
        assert!(condition.timer.is_none());
    }
}
