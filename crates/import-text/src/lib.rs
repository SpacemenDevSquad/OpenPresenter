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

mod headers;
mod sections;
mod songselect_footer;

use crate::headers::{header_name, is_header};
use crate::sections::{even_chunks, labeled, paragraphs};
use crate::songselect_footer::{read_footer, take_footer};
use model::{Item, Slide, SlideSize, title_key};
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
    read(text, None, fallback_title, options)
}

/// Reads lyrics someone pasted, with the title they typed. If that is
/// empty, the title is the one the text gives, or its first line.
pub fn read_pasted_text(text: &str, typed_title: &str, options: &Options) -> Item {
    let first_line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !is_header(line))
        .unwrap_or("Untitled");
    let typed_title = Some(typed_title.trim()).filter(|title| !title.is_empty());
    read(text, typed_title, first_line, options)
}

/// `chosen_title` is used instead of the text's own title.
fn read(text: &str, chosen_title: Option<&str>, fallback_title: &str, options: &Options) -> Item {
    let text = text.trim_start_matches('\u{feff}');
    let mut paragraphs = paragraphs(text);
    let footer = take_footer(&mut paragraphs);
    let structured = footer.is_some() || paragraphs.iter().any(|paragraph| is_header(paragraph[0]));
    if !structured {
        let slides = paragraphs
            .iter()
            .map(|paragraph| Slide::from_text(paragraph.join("\n"), options.size))
            .collect();
        return Item::deck(chosen_title.unwrap_or(fallback_title), options.size, slides);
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
    let title = chosen_title.map_or(title, str::to_string);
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

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
