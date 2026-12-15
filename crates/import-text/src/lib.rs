//! # Text import
//!
//! Turns plain-text lyrics into a deck (ADR-0007). Two kinds of file are
//! understood:
//!
//! - **Song lyrics with section headers**, such as a CCLI SongSelect
//!   "lyrics" download:
//!   ```text
//!   Hope Of The Ages
//!
//!   Verse 1
//!   The prophets had glimpsed
//!   …
//!
//!   Chorus
//!   …
//!
//!   David Fournier, George Romanacce, Jon Althoff
//!   CCLI Song #7160123
//!   © 2020 Sovereign Grace Worship
//!   For use solely with the SongSelect® Terms of Use.  All rights reserved. www.ccli.com
//!   CCLI License #167636
//!   ```
//!   The first line is the title. Each section (Verse 1, Chorus, Bridge…)
//!   becomes slides of at most [`Options::lines_per_slide`] lines, split
//!   evenly, labeled with the section's name and colored in turn
//!   ([`model::assign_preset_colors`]). The footer fills in the deck's song
//!   details (authors, copyright, CCLI number) and, with
//!   [`Options::title_slide`], a Title slide.
//! - **Anything else:** each block of lines between blank lines is one
//!   slide, titled after the file, as before.
//!
//! ## Boundaries
//!
//! - Reads text; produces `model` types. No UI, no database.
//! - Used by the operator only.

use model::{DeckInfo, Item, Slide, SlideLabel, SlideSize, title_key};
use std::path::{Path, PathBuf};

/// How imported text becomes slides (from Settings → Deck).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The size the deck's slides are made for.
    pub size: SlideSize,
    /// The most lines a slide of a song section gets (at least 1).
    pub lines_per_slide: usize,
    /// Start a song with a Title slide: its title, authors, CCLI song
    /// number and the church's CCLI license number.
    pub title_slide: bool,
}

/// What can go wrong when importing.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file couldn't be read.
    #[error("couldn't read {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
}

/// Reads a text file as a deck. The file's name (without a SongSelect
/// "-lyrics" ending) is the title when the text doesn't give one.
pub fn read_text_file(path: &Path, options: &Options) -> Result<Item, ImportError> {
    let bytes = std::fs::read(path).map_err(|source| ImportError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // Lyrics saved by older Windows programs may not be UTF-8: invalid
    // bytes become replacement characters rather than failing.
    let text = String::from_utf8_lossy(&bytes);
    Ok(read_text(&text, &title_from_file_name(path), options))
}

/// Reads lyrics text as a deck titled `fallback_title` unless the text
/// gives a title.
pub fn read_text(text: &str, fallback_title: &str, options: &Options) -> Item {
    let text = text.trim_start_matches('\u{feff}');
    let mut paragraphs = paragraphs(text);
    let footer = take_footer(&mut paragraphs);
    let structured = footer.is_some() || paragraphs.iter().any(|paragraph| is_header(paragraph[0]));
    if !structured {
        let slides = paragraphs
            .iter()
            .map(|paragraph| Slide::from_text(paragraph.join("\n"), options.size))
            .collect();
        return Item::deck(fallback_title, options.size, slides);
    }

    // A first paragraph of one line that isn't a section header is the title.
    let title = match paragraphs.first() {
        Some(first) if first.len() == 1 && !is_header(first[0]) => {
            let title = first[0].trim().to_string();
            paragraphs.remove(0);
            title
        }
        _ => fallback_title.to_string(),
    };
    let details = footer.as_deref().map(read_footer).unwrap_or_default();

    let mut slides = Vec::new();
    if options.title_slide {
        let mut lines = vec![title.clone()];
        lines.extend(
            [
                details.info.author.clone(),
                details
                    .info
                    .ccli_number
                    .map(|number| format!("CCLI #{number}"))
                    .unwrap_or_default(),
                details
                    .license
                    .as_ref()
                    .map(|license| format!("CCLI License #{license}"))
                    .unwrap_or_default(),
            ]
            .into_iter()
            .filter(|line| !line.is_empty()),
        );
        slides.push(labeled(
            Slide::from_text(lines.join("\n"), options.size),
            "Title",
        ));
    }
    // A header on its own (with a blank line before its lyrics) names the
    // next block.
    let mut pending_label: Option<String> = None;
    for paragraph in &paragraphs {
        let (label, lines) = if is_header(paragraph[0]) {
            (Some(header_name(paragraph[0])), &paragraph[1..])
        } else {
            (pending_label.take(), &paragraph[..])
        };
        if lines.is_empty() {
            pending_label = label;
            continue;
        }
        for chunk in even_chunks(lines, options.lines_per_slide) {
            let slide = Slide::from_text(chunk.join("\n"), options.size);
            slides.push(match &label {
                Some(label) => labeled(slide, label),
                None => slide,
            });
        }
    }

    // Sections colored in turn, in the order they first appear.
    let mut names: Vec<String> = Vec::new();
    for slide in &slides {
        if let Some(label) = &slide.label {
            let key = title_key(&label.name);
            if !names.contains(&key) {
                names.push(key);
            }
        }
    }
    model::assign_preset_colors(&mut slides, &names);

    let mut item = Item::deck(title, options.size, slides);
    item.info = details.info;
    item
}

/// The title a file's name gives: its name without the extension, and
/// without the "-lyrics" SongSelect adds ("Hope Of The Ages-lyrics.txt").
fn title_from_file_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let trimmed = stem
        .strip_suffix("-lyrics")
        .or_else(|| stem.strip_suffix("-Lyrics"))
        .unwrap_or(&stem)
        .trim();
    if trimmed.is_empty() {
        "Imported slides".to_string()
    } else {
        trimmed.to_string()
    }
}

/// The text's blocks of lines between blank lines, with trailing spaces
/// removed. Lines that hold only spaces count as blank.
fn paragraphs(text: &str) -> Vec<Vec<&str>> {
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

/// Section names a header may start with (any capitalization).
const SECTION_NAMES: &[&str] = &[
    "verse",
    "chorus",
    "pre-chorus",
    "prechorus",
    "pre chorus",
    "post-chorus",
    "bridge",
    "tag",
    "intro",
    "outro",
    "ending",
    "interlude",
    "instrumental",
    "refrain",
    "coda",
    "vamp",
    "misc",
    "turnaround",
    "hook",
    "breakdown",
];

/// True for a section header: a known section name, optionally followed
/// by a short number or letter ("Verse 1", "Chorus 2", "Verse 1a") and a
/// colon, possibly in brackets ("[Bridge]").
fn is_header(line: &str) -> bool {
    let name = header_name(line).to_lowercase();
    if name.len() > 30 {
        return false;
    }
    SECTION_NAMES.iter().any(|section| {
        name.strip_prefix(section).is_some_and(|rest| {
            let rest = rest.trim();
            rest.is_empty() || (rest.len() <= 3 && rest.chars().all(|c| c.is_ascii_alphanumeric()))
        })
    })
}

/// A header as a label: without brackets or a final colon ("[Verse 1]:" →
/// "Verse 1").
fn header_name(line: &str) -> String {
    line.trim()
        .trim_start_matches(['[', '('])
        .trim_end_matches(':')
        .trim_end_matches([']', ')'])
        .trim()
        .to_string()
}

/// `slide` with a label (colored later).
fn labeled(mut slide: Slide, name: &str) -> Slide {
    slide.label = Some(SlideLabel {
        name: name.to_string(),
        color: SlideLabel::DEFAULT_COLOR,
    });
    slide
}

/// `lines` in as few slides of at most `most` lines as possible, as even
/// as possible: 6 lines at most 4 → 3 + 3; 5 at most 2 → 2 + 2 + 1.
fn even_chunks<'a>(lines: &'a [&'a str], most: usize) -> Vec<&'a [&'a str]> {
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

/// What a song's footer says.
#[derive(Debug, Default, PartialEq)]
struct Footer {
    info: DeckInfo,
    /// The church's CCLI license number, for the Title slide.
    license: Option<String>,
}

/// Takes the footer (song details) off the end: the last block, when it
/// has a CCLI song number, a copyright line or a CCLI license line.
fn take_footer(paragraphs: &mut Vec<Vec<&str>>) -> Option<Vec<String>> {
    let last = paragraphs.last()?;
    let is_footer = last.iter().any(|line| {
        let lower = line.to_lowercase();
        lower.starts_with("ccli song")
            || lower.starts_with("ccli license")
            || lower.starts_with('©')
            || lower.starts_with("(c)")
            || lower.starts_with("copyright")
    });
    if !is_footer {
        return None;
    }
    paragraphs
        .pop()
        .map(|lines| lines.iter().map(|line| line.to_string()).collect())
}

/// Reads a footer's lines: authors, "CCLI Song #…", "© …", "CCLI License
/// #…"; SongSelect's terms-of-use line is left out.
fn read_footer(lines: &[String]) -> Footer {
    let mut footer = Footer::default();
    for line in lines {
        let line = line.trim();
        let lower = line.to_lowercase();
        if lower.starts_with("ccli song") {
            footer.info.ccli_number = digits_of(line).and_then(|digits| digits.parse().ok());
        } else if lower.starts_with("ccli license") {
            footer.license = digits_of(line);
        } else if let Some(rest) = line
            .strip_prefix('©')
            .or_else(|| line.strip_prefix("(c)"))
            .or_else(|| line.strip_prefix("(C)"))
            .or_else(|| {
                lower
                    .starts_with("copyright")
                    .then(|| &line["copyright".len()..])
            })
        {
            footer.info.copyright = rest.trim().to_string();
        } else if lower.starts_with("for use solely") || lower.contains("www.ccli.com") {
            // SongSelect's terms of use.
        } else if footer.info.author.is_empty() {
            footer.info.author = line.to_string();
        }
    }
    footer
}

/// The first run of digits in `line`.
fn digits_of(line: &str) -> Option<String> {
    let digits: String = line
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then_some(digits)
}

#[cfg(test)]
mod tests;
