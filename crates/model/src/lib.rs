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
//! Phase 1: a text-only [`Slide`] and [`slides_from_text`], which splits plain
//! text into slides.

/// One slide: the text shown on screen at a time.
///
/// In Phase 1 a slide is only text. Lines are separated by `\n`. Styling,
/// backgrounds and sections come in later phases.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
    fn empty_text_gives_no_slides() {
        assert!(slides_from_text("").is_empty());
        assert!(slides_from_text("\n \n\t\n").is_empty());
    }
}
