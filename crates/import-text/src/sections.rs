//! Splitting text into slides.

use model::{Slide, SlideLabel};

/// The text's blocks of lines between blank lines, with trailing spaces
/// removed. Lines that hold only spaces count as blank.
pub(crate) fn paragraphs(text: &str) -> Vec<Vec<&str>> {
    let mut paragraphs: Vec<Vec<&str>> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    paragraphs
}

/// `slide` with a label (colored later).
pub(crate) fn labeled(mut slide: Slide, name: &str) -> Slide {
    slide.label = Some(SlideLabel {
        name: name.to_string(),
        color: SlideLabel::DEFAULT_COLOR,
    });
    slide
}

/// `lines` in as few slides of at most `most` lines as possible, as even
/// as possible: 6 lines at most 4 → 3 + 3; 5 at most 2 → 2 + 2 + 1.
pub(crate) fn even_chunks<'a>(lines: &'a [&'a str], most: usize) -> Vec<&'a [&'a str]> {
    let most = most.max(1);
    let count = lines.len().div_ceil(most);
    if count == 0 {
        return Vec::new();
    }
    let base = lines.len() / count;
    let longer = lines.len() % count;
    let mut chunks = Vec::with_capacity(count);
    let mut start = 0;
    for index in 0..count {
        let length = base + usize::from(index < longer);
        chunks.push(&lines[start..start + length]);
        start += length;
    }
    chunks
}
