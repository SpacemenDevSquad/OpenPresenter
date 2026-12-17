//! Reading a song.

use crate::error::ImportError;
use crate::paths::{file_stem, is_song_file, read};
use crate::{colors, convert, proto};
use model::{Color, DeckInfo, Item, SlideLabel};
use prost::Message;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A song read from ProPresenter.
#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    /// The song as a deck (default fade).
    pub item: Item,
    /// What couldn't be imported, in plain words, for the user.
    pub problems: Vec<String>,
    /// Slides whose label had no color in the file (filled in by
    /// [`colors::fill`] before the song is handed out).
    pub(crate) uncolored: Vec<usize>,
}

/// Reads a ProPresenter 7 song from a `.pro` file. The deck gets the slide
/// size of ProPresenter's shape (see `convert::deck_size`); the file's name
/// is used if the song has none.
pub fn read_song_file(path: &Path) -> Result<Song, ImportError> {
    let bytes = read(path)?;
    read_song(&bytes, &file_stem(path), None)
}

/// Reads several `.pro` files as one import: a group with no color in one
/// song can take its color from a group with the same name in another (see
/// the `colors` module). Each file's result is returned in order.
pub fn read_song_files(paths: &[PathBuf]) -> Vec<(PathBuf, Result<Song, ImportError>)> {
    let mut results: Vec<(PathBuf, Result<Song, ImportError>)> = paths
        .iter()
        .map(|path| {
            let song =
                read(path).and_then(|bytes| read_song_uncolored(&bytes, &file_stem(path), None));
            (path.clone(), song)
        })
        .collect();
    let mut songs: Vec<&mut Song> = results
        .iter_mut()
        .filter_map(|(_, result)| result.as_mut().ok())
        .collect();
    color_songs(&mut songs);
    results
}

/// Fills in the missing label colors of `songs`, as one import.
fn color_songs(songs: &mut [&mut Song]) {
    let mut decks: Vec<Item> = songs
        .iter_mut()
        .map(|song| std::mem::take(&mut song.item))
        .collect();
    let uncolored: Vec<Vec<usize>> = songs
        .iter_mut()
        .map(|song| std::mem::take(&mut song.uncolored))
        .collect();
    colors::fill(&mut decks, &uncolored);
    for (song, deck) in songs.iter_mut().zip(decks) {
        song.item = deck;
    }
}

/// Reads a ProPresenter 7 song from the bytes of a `.pro` file.
///
/// - `fallback_title` is used when the song has no name.
/// - `arrangement` is the ID of the arrangement to use (a playlist entry
///   can choose one); `None` uses the song's own choice.
pub fn read_song(
    bytes: &[u8],
    fallback_title: &str,
    arrangement: Option<&str>,
) -> Result<Song, ImportError> {
    let mut song = read_song_uncolored(bytes, fallback_title, arrangement)?;
    color_songs(&mut [&mut song]);
    Ok(song)
}

/// [`read_song`] without filling in missing label colors.
pub(crate) fn read_song_uncolored(
    bytes: &[u8],
    fallback_title: &str,
    arrangement: Option<&str>,
) -> Result<Song, ImportError> {
    let presentation = proto::Presentation::decode(bytes)
        .map_err(|_| ImportError::NotASong(fallback_title.to_string()))?;
    if presentation.name.is_empty() && presentation.cues.is_empty() {
        return Err(ImportError::NotASong(fallback_title.to_string()));
    }
    let title = match presentation.name.trim() {
        "" => fallback_title.to_string(),
        name => name.to_string(),
    };

    // Slides keep ProPresenter's layout, on the deck size of the same shape.
    let source = convert::size::source_size(&presentation);
    let deck_size = convert::size::deck_size(source);
    let mut unsupported = convert::Unsupported::default();
    let mut slides = Vec::new();
    let mut uncolored = Vec::new();
    let mut with_media = 0;
    // Disabled slides stay disabled (ADR-0005). A song where no slide says
    // it is enabled comes from software that doesn't write the flag: all
    // of its slides are enabled.
    let writes_enabled = presentation.cues.iter().any(|cue| cue.is_enabled);
    for (group, cue) in cue_order(&presentation, arrangement) {
        let (mut slide, has_media) = convert::convert_cue(cue, source, deck_size, &mut unsupported);
        if has_media {
            with_media += 1;
        }
        slide.label = group.and_then(label_of);
        slide.disabled = writes_enabled && !cue.is_enabled;
        if group.is_some_and(|group| group.color.is_none()) && slide.label.is_some() {
            uncolored.push(slides.len());
        }
        slides.push(slide);
    }

    let mut problems = Vec::new();
    if with_media > 0 {
        problems.push(format!(
            "“{title}”: {} had pictures, video or audio, which OpenPresenter doesn't import yet.",
            plural(with_media, "slide")
        ));
    }
    let kinds = unsupported.kinds();
    if !kinds.is_empty() {
        problems.push(format!(
            "“{title}”: some styling isn't imported yet: {}.",
            kinds.join(", ")
        ));
    }
    let mut item = Item::deck(title, deck_size, slides);
    item.info = info_of(presentation.ccli.as_ref());
    Ok(Song {
        item,
        problems,
        uncolored,
    })
}

/// Every `.pro` file in `folder` and its subfolders, sorted by path.
/// Hidden files and folders are skipped, and so are links to folders (so a
/// link back to a parent can't loop forever).
pub fn find_songs(folder: &Path) -> Vec<PathBuf> {
    let mut songs = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            tracing::warn!(folder = %folder.display(), "couldn't list a folder");
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(path),
                Ok(kind) if kind.is_file() && is_song_file(&path) => songs.push(path),
                _ => {}
            }
        }
    }
    songs.sort();
    songs
}

/// The cues of `presentation` in slide order, each with its group.
fn cue_order<'a>(
    presentation: &'a proto::Presentation,
    arrangement: Option<&str>,
) -> Vec<(Option<&'a proto::Group>, &'a proto::Cue)> {
    let cues: HashMap<&str, &proto::Cue> = presentation
        .cues
        .iter()
        .filter_map(|cue| Some((id(cue.uuid.as_ref())?, cue)))
        .collect();
    if presentation.cue_groups.is_empty() {
        return presentation.cues.iter().map(|cue| (None, cue)).collect();
    }
    let groups: HashMap<&str, &proto::CueGroup> = presentation
        .cue_groups
        .iter()
        .filter_map(|group| Some((id(group.group.as_ref()?.uuid.as_ref())?, group)))
        .collect();
    let chosen = arrangement
        .or_else(|| id(presentation.selected_arrangement.as_ref()))
        .and_then(|wanted| {
            presentation
                .arrangements
                .iter()
                .find(|arrangement| id(arrangement.uuid.as_ref()) == Some(wanted))
        })
        .or_else(|| presentation.arrangements.first())
        .filter(|arrangement| !arrangement.group_identifiers.is_empty());
    let order: Vec<&proto::CueGroup> = match chosen {
        Some(arrangement) => arrangement
            .group_identifiers
            .iter()
            .filter_map(|group| groups.get(id(Some(group))?).copied())
            .collect(),
        None => presentation.cue_groups.iter().collect(),
    };
    order
        .into_iter()
        .flat_map(|group| {
            group
                .cue_identifiers
                .iter()
                .filter_map(|cue| cues.get(id(Some(cue))?).copied())
                .map(move |cue| (group.group.as_ref(), cue))
        })
        .collect()
}

/// A group as a slide label; none for a group without a name. A group
/// without a color gets a placeholder, replaced by [`colors::fill`].
fn label_of(group: &proto::Group) -> Option<SlideLabel> {
    let name = group.name.trim();
    (!name.is_empty()).then(|| SlideLabel {
        name: name.to_string(),
        color: group
            .color
            .as_ref()
            .map_or(SlideLabel::DEFAULT_COLOR, opaque_color),
    })
}

/// A ProPresenter color, fully opaque (labels and dividers are solid bars).
pub(crate) fn opaque_color(color: &proto::Color) -> Color {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::rgba(
        channel(color.red),
        channel(color.green),
        channel(color.blue),
        255,
    )
}

fn info_of(ccli: Option<&proto::Ccli>) -> DeckInfo {
    let Some(ccli) = ccli else {
        return DeckInfo::default();
    };
    let author = match ccli.author.trim() {
        "" => ccli.artist_credits.trim(),
        author => author,
    };
    let publisher = ccli.publisher.trim();
    // ProPresenter usually starts the publisher line with the year already.
    let year = (ccli.copyright_year > 0)
        .then(|| ccli.copyright_year.to_string())
        .filter(|year| !publisher.contains(year.as_str()));
    let copyright = [year.as_deref().unwrap_or(""), publisher]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    DeckInfo {
        author: author.to_string(),
        copyright,
        ccli_number: (ccli.song_number > 0).then_some(ccli.song_number),
    }
}

pub(crate) fn id(uuid: Option<&proto::Uuid>) -> Option<&str> {
    uuid.map(|uuid| uuid.string.as_str())
        .filter(|id| !id.is_empty())
}

fn plural(count: usize, word: &str) -> String {
    if count == 1 {
        format!("1 {word}")
    } else {
        format!("{count} {word}s")
    }
}

#[cfg(test)]
#[path = "../tests/unit/song.rs"]
mod tests;
