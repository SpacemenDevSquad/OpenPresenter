//! # OpenPresenter model
//!
//! The plain data types everything else is built on: songs, slides,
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
//! - Phase 3: a [`Presentation`] is a list of [`Item`]s (such as songs), each
//!   with its slides.
//! - Phase 4: the library: a [`LibrarySong`] has a title, a category and
//!   slides; a whole [`Library`] is what `.oplib` files hold (ADR-0008).
//!   Slides are made of styled [`TextBox`]es, laid out on a [`SlideSize`]
//!   chosen per presentation and per library song (ADR-0009).
//!
//! ## Changing these types changes the file format
//!
//! [`Presentation`], [`Item`] and [`Slide`] are saved in `.opp` files, and
//! [`Library`] and [`LibrarySong`] in `.oplib` files, with `postcard`, which
//! stores no field names (ADR-0006, ADR-0008). Adding, removing or
//! reordering a field changes the format: bump the `.opp` format version and
//! add code that converts older files. They are also sent over the protocol
//! (ADR-0005), so the protocol version must be bumped too.

use serde::{Deserialize, Serialize};

/// The font used when none is chosen. It is bundled with the app, so it is
/// always available (ADR-0009).
pub const DEFAULT_FONT_FAMILY: &str = "Noto Sans";

/// Empty space kept around a new full-slide text box, as a fraction of the
/// slide's width (left and right) and height (top and bottom).
const DEFAULT_MARGIN_FRACTION: f64 = 0.05;

/// Font size of a new text box, as a fraction of the slide height. With
/// shrink to fit on, longer text is drawn smaller.
const DEFAULT_FONT_FRACTION: f64 = 0.10;

/// The size slides are designed at, in slide pixels (ADR-0009).
///
/// Each presentation and library song has one. Text box positions and font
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

/// A colour, without transparency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    /// Red, 0–255.
    pub red: u8,
    /// Green, 0–255.
    pub green: u8,
    /// Blue, 0–255.
    pub blue: u8,
}

impl Rgb {
    /// White, the default text colour.
    pub const WHITE: Self = Self::new(0xFF, 0xFF, 0xFF);

    /// A colour from its red, green and blue parts.
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// The colour as `#RRGGBB`.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    /// Reads `#RRGGBB` or `RRGGBB` (any capitals, spaces around it
    /// allowed). `None` for anything else.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().trim_start_matches('#');
        if digits.len() != 6 || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let part = |range: std::ops::Range<usize>| u8::from_str_radix(&digits[range], 16).ok();
        Some(Self::new(part(0..2)?, part(2..4)?, part(4..6)?))
    }
}

/// How the lines of a text box line up across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextAlignment {
    /// Lines start at the left edge.
    Left,
    /// Lines are centred.
    #[default]
    Center,
    /// Lines end at the right edge.
    Right,
}

/// How a text box's text looks. It applies to the whole box.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextStyle {
    /// Font family name, such as "Noto Sans". A family that isn't
    /// installed is drawn in [`DEFAULT_FONT_FAMILY`].
    pub font_family: String,
    /// Font size in slide pixels. With [`shrink_to_fit`](Self::shrink_to_fit)
    /// this is the largest size used.
    pub font_size: u32,
    /// Draw the text smaller when it doesn't fit the box at
    /// [`font_size`](Self::font_size).
    pub shrink_to_fit: bool,
    /// Font weight, 100 (thin) to 900 (black); 400 is regular, 700 bold.
    pub weight: u16,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Text colour.
    pub color: Rgb,
    /// Line alignment. Text is always centred top to bottom.
    pub alignment: TextAlignment,
}

impl TextStyle {
    /// The style of new text boxes on slides of `size`: Noto Sans, regular,
    /// white, centred, shrink to fit, 10% of the slide height.
    pub fn default_for(size: SlideSize) -> Self {
        Self {
            font_family: DEFAULT_FONT_FAMILY.to_string(),
            font_size: ((f64::from(size.height) * DEFAULT_FONT_FRACTION).round() as u32).max(1),
            shrink_to_fit: true,
            weight: 400,
            italic: false,
            underline: false,
            strikethrough: false,
            color: Rgb::WHITE,
            alignment: TextAlignment::Center,
        }
    }
}

/// A box of text on a slide. Position and size are in slide pixels, from
/// the slide's top-left corner; a box may reach past the slide's edges.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextBox {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width (at least 1).
    pub width: u32,
    /// Height (at least 1).
    pub height: u32,
    /// The text. May contain `\n` line breaks.
    pub text: String,
    /// How the text looks.
    pub style: TextStyle,
}

impl TextBox {
    /// A box filling a slide of `size` inside a 5% margin, in the default
    /// style. Text imports make one per slide.
    pub fn filling(size: SlideSize, text: impl Into<String>) -> Self {
        let margin_x = (f64::from(size.width) * DEFAULT_MARGIN_FRACTION).round() as u32;
        let margin_y = (f64::from(size.height) * DEFAULT_MARGIN_FRACTION).round() as u32;
        Self {
            x: margin_x as i32,
            y: margin_y as i32,
            width: size.width.saturating_sub(2 * margin_x).max(1),
            height: size.height.saturating_sub(2 * margin_y).max(1),
            text: text.into(),
            style: TextStyle::default_for(size),
        }
    }
}

/// One slide: what is shown on screen at a time.
///
/// For now a slide is a set of [`TextBox`]es on black, drawn in order (later
/// boxes on top). Backgrounds, images and video come in later phases.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Slide {
    /// The slide's text boxes, back to front.
    pub text_boxes: Vec<TextBox>,
}

impl Slide {
    /// A slide with `text` in one box that fills a slide of `size`.
    pub fn from_text(text: impl Into<String>, size: SlideSize) -> Self {
        Self {
            text_boxes: vec![TextBox::filling(size, text)],
        }
    }

    /// All the slide's text, box after box, separated by line breaks. Used
    /// for search and for labels where there is no image yet.
    pub fn text(&self) -> String {
        self.text_boxes
            .iter()
            .map(|text_box| text_box.text.as_str())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The slide as it should look on slides of size `to`, when it was made
    /// for `from`: positions and sizes are stretched to match, and font
    /// sizes follow the smaller of the two stretches so text still fits.
    pub fn scaled(&self, from: SlideSize, to: SlideSize) -> Self {
        if from == to || from.width == 0 || from.height == 0 {
            return self.clone();
        }
        let scale_x = f64::from(to.width) / f64::from(from.width);
        let scale_y = f64::from(to.height) / f64::from(from.height);
        let scale_font = scale_x.min(scale_y);
        let scale = |value: f64, by: f64| (value * by).round();
        Self {
            text_boxes: self
                .text_boxes
                .iter()
                .map(|text_box| TextBox {
                    x: scale(f64::from(text_box.x), scale_x) as i32,
                    y: scale(f64::from(text_box.y), scale_y) as i32,
                    width: (scale(f64::from(text_box.width), scale_x) as u32).max(1),
                    height: (scale(f64::from(text_box.height), scale_y) as u32).max(1),
                    text: text_box.text.clone(),
                    style: TextStyle {
                        font_size: (scale(f64::from(text_box.style.font_size), scale_font) as u32)
                            .max(1),
                        ..text_box.style.clone()
                    },
                })
                .collect(),
        }
    }
}

/// A named group of slides in a presentation, such as one song.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Item {
    /// Name shown above the item's slides, such as the song title.
    pub title: String,
    /// The item's slides, in order.
    pub slides: Vec<Slide>,
}

/// A whole presentation, such as a Sunday service: items in order.
///
/// Self-contained by design: everything needed to show it is inside, so a
/// saved `.opp` file can be copied to another computer. (Fonts are the
/// exception: a system font missing on the other computer is drawn in
/// [`DEFAULT_FONT_FAMILY`].)
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Presentation {
    /// The size every slide is designed at.
    pub slide_size: SlideSize,
    /// Items in running order.
    pub items: Vec<Item>,
}

impl Presentation {
    /// Every slide of every item, in running order. Live control (next,
    /// previous, go to slide N) counts slides in this order.
    pub fn slides(&self) -> impl Iterator<Item = &Slide> {
        self.items.iter().flat_map(|item| &item.slides)
    }

    /// Total number of slides across all items.
    pub fn slide_count(&self) -> usize {
        self.items.iter().map(|item| item.slides.len()).sum()
    }
}

/// A song in the library (ADR-0008).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LibrarySong {
    /// Song title. Two songs whose [`title_key`]s match count as the same
    /// song.
    pub title: String,
    /// Category name, or `None` for no category.
    pub category: Option<String>,
    /// The size the song's slides are designed at.
    pub slide_size: SlideSize,
    /// The song's slides, in order.
    pub slides: Vec<Slide>,
}

impl LibrarySong {
    /// The song as an item of a presentation whose slides are `slide_size`
    /// (its category isn't part of it). Slides are scaled to that size.
    pub fn to_item(&self, slide_size: SlideSize) -> Item {
        Item {
            title: self.title.clone(),
            slides: self
                .slides
                .iter()
                .map(|slide| slide.scaled(self.slide_size, slide_size))
                .collect(),
        }
    }
}

/// A whole library, as exported to and imported from `.oplib` files.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Library {
    /// Every category, including empty ones.
    pub categories: Vec<String>,
    /// Every song.
    pub songs: Vec<LibrarySong>,
}

/// The form of a title used to decide whether two songs are the same:
/// lowercase, with runs of spaces collapsed and the ends trimmed. "Amazing
/// Grace" and " amazing   grace" give the same key.
pub fn title_key(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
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
            slide_size: size,
            items: vec![
                Item {
                    title: "Welcome".into(),
                    slides: vec![Slide::from_text("Hello", size)],
                },
                Item {
                    title: "Amazing Grace".into(),
                    slides: slides_from_text("Verse 1\n\nVerse 2", size),
                },
            ],
        };
        assert_eq!(presentation.slide_count(), 3);
        let texts: Vec<String> = presentation.slides().map(Slide::text).collect();
        assert_eq!(texts, ["Hello", "Verse 1", "Verse 2"]);
        assert_eq!(Presentation::default().slide_count(), 0);
    }

    #[test]
    fn title_keys_ignore_case_and_extra_spaces() {
        assert_eq!(title_key("Amazing Grace"), "amazing grace");
        assert_eq!(title_key("  amazing\t  GRACE "), "amazing grace");
        assert_ne!(title_key("Amazing Grace"), title_key("Amazing Grace (2)"));
    }

    #[test]
    fn a_library_song_becomes_an_item_without_its_category() {
        let size = SlideSize::default();
        let song = LibrarySong {
            title: "Song".into(),
            category: Some("Hymns".into()),
            slide_size: size,
            slides: vec![Slide::from_text("Line", size)],
        };
        assert_eq!(
            song.to_item(size),
            Item {
                title: "Song".into(),
                slides: vec![Slide::from_text("Line", size)],
            }
        );
    }

    #[test]
    fn a_library_song_is_scaled_to_the_presentation() {
        let song = LibrarySong {
            title: "Song".into(),
            category: None,
            slide_size: SlideSize::WIDESCREEN,
            slides: vec![Slide::from_text("Line", SlideSize::WIDESCREEN)],
        };
        let item = song.to_item(SlideSize::STANDARD);
        assert_eq!(item.slides[0].text_boxes[0].width, 1296);
        assert_eq!(item.slides[0].text_boxes[0].height, 972);
    }

    #[test]
    fn empty_text_gives_no_slides() {
        assert!(slides_from_text("", SlideSize::default()).is_empty());
        assert!(slides_from_text("\n \n\t\n", SlideSize::default()).is_empty());
    }

    #[test]
    fn a_text_slide_fills_the_slide_inside_the_margin() {
        let slide = Slide::from_text("Hi", SlideSize::WIDESCREEN);
        let text_box = &slide.text_boxes[0];
        assert_eq!((text_box.x, text_box.y), (96, 54));
        assert_eq!((text_box.width, text_box.height), (1728, 972));
        assert_eq!(text_box.style.font_size, 108);
        assert_eq!(text_box.style.font_family, DEFAULT_FONT_FAMILY);
        assert!(text_box.style.shrink_to_fit);
        assert_eq!(text_box.style.color, Rgb::WHITE);
        assert_eq!(text_box.style.alignment, TextAlignment::Center);
    }

    #[test]
    fn scaling_stretches_boxes_and_keeps_text_fitting() {
        let slide = Slide::from_text("Hi", SlideSize::WIDESCREEN);
        let scaled = slide.scaled(SlideSize::WIDESCREEN, SlideSize::STANDARD);
        let text_box = &scaled.text_boxes[0];
        assert_eq!((text_box.x, text_box.y), (72, 54));
        assert_eq!((text_box.width, text_box.height), (1296, 972));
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
        slide.text_boxes.push(TextBox::filling(size, ""));
        slide.text_boxes.push(TextBox::filling(size, "Two"));
        assert_eq!(slide.text(), "One\nTwo");
    }

    #[test]
    fn colours_read_and_write_hex() {
        assert_eq!(Rgb::new(0x3B, 0x6B, 0xFF).to_hex(), "#3B6BFF");
        assert_eq!(Rgb::from_hex(" #3b6bff "), Some(Rgb::new(0x3B, 0x6B, 0xFF)));
        assert_eq!(Rgb::from_hex("FFFFFF"), Some(Rgb::WHITE));
        assert_eq!(Rgb::from_hex("#FFF"), None);
        assert_eq!(Rgb::from_hex("#GGGGGG"), None);
        assert_eq!(Rgb::from_hex("#ÄÄÄ"), None);
    }
}
