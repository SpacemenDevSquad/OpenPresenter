//! Reading a playlist, with its songs.

use crate::error::ImportError;
use crate::paths::{file_stem, is_song_file, read, url_file_name, url_file_stem, url_to_path};
use crate::song::{id, opaque_color, read_song_uncolored};
use crate::{colors, convert, proto};
use model::{Item, Presentation, SlideLabel, SlideSize};
use prost::Message;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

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
    let document = proto::playlist::PlaylistDocument::decode(document.as_slice())
        .map_err(|_| ImportError::NotAPlaylist(name.clone()))?;
    let root = document
        .root_node
        .ok_or_else(|| ImportError::NotAPlaylist(name.clone()))?;
    Ok(convert_playlist(&root, &name, &songs))
}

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

fn convert_playlist(
    root: &proto::playlist::Playlist,
    file_name: &str,
    songs: &SongSource,
) -> Playlist {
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
fn collect_playlists<'a>(
    playlist: &'a proto::playlist::Playlist,
    lists: &mut Vec<&'a proto::playlist::Playlist>,
) {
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
    entry: &proto::playlist::PlaylistItem,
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
        let deck_size = convert::size::deck_size(source);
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

#[cfg(test)]
#[path = "../tests/unit/playlist.rs"]
mod tests;
