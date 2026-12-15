//! # ProPresenter 7 import
//!
//! Turns ProPresenter 7 songs (`.pro` files) and playlists (`.proplaylist`
//! files) into OpenPresenter decks and playlists (ADR-0007).
//!
//! What comes over:
//! - each slide's **text** (every text box on it, one after another; fonts,
//!   colors and positions aren't imported);
//! - **groups** (Verse 1, Chorus) as slide labels, with their colors;
//! - the slide order of the song's **arrangement** (the one chosen in
//!   ProPresenter or in the playlist, else the first), so repeated choruses
//!   appear where they are sung; without one, each group once, in order;
//! - the song's **author, copyright and CCLI number**;
//! - in playlists: songs in order, and **headers** as dividers.
//!
//! What doesn't is reported, never dropped silently: pictures, video and
//! audio on slides, and playlist entries that aren't songs.
//!
//! ## Boundaries
//!
//! - Reads files; produces `model` types. No UI, no database.
//! - Used by the operator only.

mod colors;
mod convert;
mod proto;
mod rtf;

use model::{Color, DeckInfo, Item, Presentation, SlideLabel, SlideSize};
use prost::Message;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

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
    /// The file isn't a ProPresenter 7 song.
    #[error("“{0}” isn't a ProPresenter 7 song")]
    NotASong(String),
    /// The file isn't a ProPresenter 7 playlist.
    #[error("“{0}” isn't a ProPresenter 7 playlist")]
    NotAPlaylist(String),
}

/// A song read from ProPresenter.
#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    /// The song as a deck (default fade).
    pub item: Item,
    /// What couldn't be imported, in plain words, for the user.
    pub problems: Vec<String>,
    /// Slides whose label had no color in the file (filled in by
    /// [`colors::fill`] before the song is handed out).
    uncolored: Vec<usize>,
}

/// A playlist read from ProPresenter.
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    /// The playlist's name in ProPresenter.
    pub name: String,
    /// Its songs (and headers, as dividers) in order.
    pub presentation: Presentation,
    /// What couldn't be imported, in plain words, for the user.
    pub problems: Vec<String>,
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
fn read_song_uncolored(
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
    let source = convert::source_size(&presentation);
    let deck_size = convert::deck_size(source);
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

/// True for a `.pro` file name (any capitalization).
pub fn is_song_file(path: &Path) -> bool {
    has_extension(path, "pro")
}

/// True for a `.proplaylist` file name (any capitalization).
pub fn is_playlist_file(path: &Path) -> bool {
    has_extension(path, "proplaylist")
}

/// Reads a ProPresenter 7 playlist.
///
/// A `.proplaylist` file (File → Export in ProPresenter) is a zip archive
/// with the playlist and copies of its songs; songs are found in it by file
/// name. A playlist file from ProPresenter's own folders isn't zipped; its
/// songs are read from where the playlist says they are on this computer.
pub fn read_playlist_file(path: &Path) -> Result<Playlist, ImportError> {
    let bytes = read(path)?;
    let name = file_stem(path);
    let mut songs = SongSource::OnDisk;
    let document = if bytes.starts_with(b"PK") {
        let mut archive = zip::ZipArchive::new(Cursor::new(&bytes))
            .map_err(|_| ImportError::NotAPlaylist(name.clone()))?;
        let (data, files) =
            read_archive(&mut archive).ok_or_else(|| ImportError::NotAPlaylist(name.clone()))?;
        songs = SongSource::Archive(files);
        data
    } else {
        bytes
    };
    let document = proto::PlaylistDocument::decode(document.as_slice())
        .map_err(|_| ImportError::NotAPlaylist(name.clone()))?;
    let root = document
        .root_node
        .ok_or_else(|| ImportError::NotAPlaylist(name.clone()))?;
    Ok(convert_playlist(&root, &name, &songs))
}

// ---------------------------------------------------------------------------
// Songs
// ---------------------------------------------------------------------------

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
fn opaque_color(color: &proto::Color) -> Color {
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

// ---------------------------------------------------------------------------
// Playlists
// ---------------------------------------------------------------------------

/// Where a playlist's songs are read from.
enum SongSource {
    /// Inside the `.proplaylist` archive.
    Archive(SongFiles),
    /// At the paths the playlist gives.
    OnDisk,
}

/// Song files by file name (lowercase).
type SongFiles = HashMap<String, Vec<u8>>;

/// The playlist data (the `data` file) and every song file in the archive.
fn read_archive(archive: &mut zip::ZipArchive<Cursor<&Vec<u8>>>) -> Option<(Vec<u8>, SongFiles)> {
    let mut data: Option<(usize, Vec<u8>)> = None;
    let mut songs = HashMap::new();
    for index in 0..archive.len() {
        let Ok(mut file) = archive.by_index(index) else {
            continue;
        };
        let Ok(name) = file.name().map(|name| name.replace('\\', "/")) else {
            continue;
        };
        let file_name = name.rsplit('/').next().unwrap_or_default().to_string();
        let is_data = file_name == "data";
        if !is_data && !is_song_file(Path::new(&file_name)) {
            continue;
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            tracing::warn!(%name, "couldn't read a file in the playlist archive");
            continue;
        }
        if is_data {
            // The playlist's own `data` is the one nearest the top.
            let depth = name.matches('/').count();
            if data.as_ref().is_none_or(|(best, _)| depth < *best) {
                data = Some((depth, bytes));
            }
        } else {
            songs.insert(file_name.to_lowercase(), bytes);
        }
    }
    data.map(|(_, data)| (data, songs))
}

fn convert_playlist(root: &proto::Playlist, file_name: &str, songs: &SongSource) -> Playlist {
    // A playlist file holds one playlist, possibly inside folders.
    let mut lists = Vec::new();
    collect_playlists(root, &mut lists);
    let name = lists
        .first()
        .map(|list| list.name.trim())
        .filter(|name| !name.is_empty())
        .map_or_else(|| file_name.to_string(), str::to_string);
    let mut items = Vec::new();
    let mut problems = Vec::new();
    // For each item, the slides whose label has no color yet.
    let mut uncolored: Vec<Vec<usize>> = Vec::new();
    for list in &lists {
        // Several playlists: each starts with a divider with its name.
        if lists.len() > 1 {
            items.push(Item::divider(list.name.trim(), SlideLabel::DEFAULT_COLOR));
        }
        for entry in list.items.iter().flat_map(|items| &items.items) {
            convert_entry(entry, songs, &mut items, &mut problems, &mut uncolored);
        }
    }
    colors::fill(&mut items, &uncolored);
    Playlist {
        name,
        presentation: Presentation { items },
        problems,
    }
}

/// Every playlist with entries under `playlist` (itself included), in order.
fn collect_playlists<'a>(playlist: &'a proto::Playlist, lists: &mut Vec<&'a proto::Playlist>) {
    if playlist
        .items
        .as_ref()
        .is_some_and(|items| !items.items.is_empty())
    {
        lists.push(playlist);
    }
    for child in playlist.playlists.iter().flat_map(|array| &array.playlists) {
        collect_playlists(child, lists);
    }
}

fn convert_entry(
    entry: &proto::PlaylistItem,
    songs: &SongSource,
    items: &mut Vec<Item>,
    problems: &mut Vec<String>,
    uncolored: &mut Vec<Vec<usize>>,
) {
    // `uncolored` has one entry per item; items without labels have none.
    uncolored.resize(items.len(), Vec::new());
    let name = entry.name.trim();
    if let Some(header) = &entry.header {
        let color = header
            .color
            .as_ref()
            .map_or(SlideLabel::DEFAULT_COLOR, opaque_color);
        items.push(Item::divider(name, color));
    } else if let Some(presentation) = &entry.presentation {
        let path = presentation.document_path.as_ref();
        let arrangement = id(presentation.arrangement.as_ref());
        match find_song(path, songs) {
            Some(bytes) => {
                let fallback = path.and_then(url_file_stem).unwrap_or_else(|| name.to_string());
                match read_song_uncolored(&bytes, &fallback, arrangement) {
                    Ok(song) => {
                        items.push(song.item);
                        uncolored.push(song.uncolored);
                        problems.extend(song.problems);
                    }
                    Err(error) => problems.push(format!("{error}; it was left out.")),
                }
            }
            None => problems.push(format!(
                "“{name}” wasn't found (the playlist refers to a song that isn't in it); it was left out."
            )),
        }
    } else if let Some(cue) = &entry.cue {
        // A single slide placed in the playlist: a deck with that slide.
        let source = cue
            .actions
            .iter()
            .find_map(|action| {
                action
                    .slide
                    .as_ref()?
                    .presentation
                    .as_ref()?
                    .base_slide
                    .as_ref()?
                    .size
                    .as_ref()
            })
            .map_or(SlideSize::WIDESCREEN, |size| SlideSize {
                width: size.width.round().max(1.0) as u32,
                height: size.height.round().max(1.0) as u32,
            });
        let deck_size = convert::deck_size(source);
        let mut unsupported = convert::Unsupported::default();
        let (slide, has_media) = convert::convert_cue(cue, source, deck_size, &mut unsupported);
        if slide.text().trim().is_empty() {
            problems.push(format!(
                "“{name}” is a slide with no text{}; it was left out.",
                if has_media {
                    " (a picture, video or audio)"
                } else {
                    ""
                }
            ));
        } else {
            items.push(Item::deck(name, deck_size, vec![slide]));
        }
    } else if let Some(linked) = entry
        .placeholder
        .as_ref()
        .and_then(|placeholder| placeholder.linked_data.as_deref())
        .or_else(|| {
            entry
                .planning_center
                .as_ref()
                .and_then(|planning_center| planning_center.linked_data.as_deref())
        })
    {
        convert_entry(linked, songs, items, problems, uncolored);
    } else if entry.placeholder.is_some() || entry.planning_center.is_some() {
        problems.push(format!(
            "“{name}” is an empty placeholder or Planning Center entry; it was left out."
        ));
    } else {
        problems.push(format!(
            "“{name}” isn't a song or a header; it was left out."
        ));
    }
}

fn find_song(path: Option<&proto::Url>, songs: &SongSource) -> Option<Vec<u8>> {
    let path = path?;
    match songs {
        SongSource::Archive(files) => {
            let file_name = url_file_name(path)?.to_lowercase();
            files.get(&file_name).cloned()
        }
        SongSource::OnDisk => std::fs::read(url_to_path(path)?).ok(),
    }
}

/// The last part of a URL's path, decoded ("Amazing Grace.pro").
fn url_file_name(url: &proto::Url) -> Option<String> {
    let path = url_path(url)?;
    let name = path.rsplit('/').next()?.to_string();
    (!name.is_empty()).then_some(name)
}

fn url_file_stem(url: &proto::Url) -> Option<String> {
    url_file_name(url).map(|name| file_stem(Path::new(&name)))
}

/// A `file://` URL (or a relative path) as a path on this computer.
fn url_to_path(url: &proto::Url) -> Option<PathBuf> {
    let path = url_path(url)?;
    // "/C:/Users/…" on Windows.
    let bytes = path.as_bytes();
    let path = if bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':' {
        &path[1..]
    } else {
        &path
    };
    Some(PathBuf::from(path))
}

/// The decoded path of a URL, with `/` separators.
fn url_path(url: &proto::Url) -> Option<String> {
    let raw = if url.absolute_string.is_empty() {
        &url.relative_path
    } else {
        &url.absolute_string
    };
    if raw.is_empty() {
        return None;
    }
    let without_scheme = raw.strip_prefix("file://").unwrap_or(raw);
    // "file://localhost/…".
    let without_host = without_scheme
        .strip_prefix("localhost")
        .unwrap_or(without_scheme);
    Some(percent_decode(without_host).replace('\\', "/"))
}

/// Decodes `%20`-style escapes (invalid ones are kept as they are).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |byte: u8| char::from(byte).to_digit(16);
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).copied().and_then(hex),
                bytes.get(index + 2).copied().and_then(hex),
            )
        {
            // Both digits are below 16, so this fits in a byte.
            decoded.push((high * 16 + low) as u8);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn id(uuid: Option<&proto::Uuid>) -> Option<&str> {
    uuid.map(|uuid| uuid.string.as_str())
        .filter(|id| !id.is_empty())
}

fn read(path: &Path) -> Result<Vec<u8>, ImportError> {
    std::fs::read(path).map_err(|source| ImportError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn has_extension(path: &Path, wanted: &str) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
}

fn plural(count: usize, word: &str) -> String {
    if count == 1 {
        format!("1 {word}")
    } else {
        format!("{count} {word}s")
    }
}

#[cfg(test)]
mod tests;
