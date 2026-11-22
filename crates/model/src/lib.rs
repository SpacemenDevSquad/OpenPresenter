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
//! - Phase 1: a text-only [`Slide`] and [`slides_from_text`], which splits
//!   plain text into slides.
//! - Phase 3: a [`Presentation`] is a list of [`Item`]s (such as songs), each
//!   with its slides.
//! - Phase 4: the library: a [`LibrarySong`] has a title, a category and
//!   slides; a whole [`Library`] is what `.oplib` files hold (ADR-0008).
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

/// One slide: the text shown on screen at a time.
///
/// In Phase 1 a slide is only text. Lines are separated by `\n`. Styling,
/// backgrounds and sections come in later phases.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Slide {
    /// The text on the slide. May contain `\n` line breaks. Never starts or
    /// ends with a blank line when built by [`slides_from_text`].
    pub text: String,
}

impl Slide {
    /// Creates a slide with the given text.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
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
/// saved `.opp` file can be copied to another computer.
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
    /// The song's slides, in order.
    pub slides: Vec<Slide>,
}

impl LibrarySong {
    /// The song as a presentation item (its category isn't part of it).
    pub fn to_item(&self) -> Item {
        Item {
            title: self.title.clone(),
            slides: self.slides.clone(),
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

/// Splits plain text into slides. One or more blank lines start a new slide.
///
/// - A line that contains only whitespace counts as blank.
/// - Both `\n` and `\r\n` line endings are accepted (files saved on Windows).
/// - Trailing whitespace is removed from each line; leading whitespace is kept.
/// - Text with no non-blank lines gives no slides.
pub fn slides_from_text(text: &str) -> Vec<Slide> {
    let mut slides = Vec::new();
    let mut current = String::new();

    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            if !current.is_empty() {
                slides.push(Slide::new(std::mem::take(&mut current)));
            }
            continue;
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
    }
    if !current.is_empty() {
        slides.push(Slide::new(current));
    }
    slides
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(input: &str) -> Vec<String> {
        slides_from_text(input)
            .into_iter()
            .map(|slide| slide.text)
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
        let presentation = Presentation {
            items: vec![
                Item {
                    title: "Welcome".into(),
                    slides: vec![Slide::new("Hello")],
                },
                Item {
                    title: "Amazing Grace".into(),
                    slides: slides_from_text("Verse 1\n\nVerse 2"),
                },
            ],
        };
        assert_eq!(presentation.slide_count(), 3);
        let texts: Vec<&str> = presentation
            .slides()
            .map(|slide| slide.text.as_str())
            .collect();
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
        let song = LibrarySong {
            title: "Song".into(),
            category: Some("Hymns".into()),
            slides: vec![Slide::new("Line")],
        };
        assert_eq!(
            song.to_item(),
            Item {
                title: "Song".into(),
                slides: vec![Slide::new("Line")],
            }
        );
    }

    #[test]
    fn empty_text_gives_no_slides() {
        assert!(slides_from_text("").is_empty());
        assert!(slides_from_text("\n \n\t\n").is_empty());
    }
}
