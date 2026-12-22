//! Adding a video or sound to the media folder.

use crate::MediaError;
use crate::video::media_folder::CONVERTING_FOLDER;
use crate::video::probe::{probe, probe_audio};
use model::{MediaHasher, MediaId, MediaKind, MediaState, StoredMedia};
use std::io::Read;
use std::path::{Path, PathBuf};

/// File extensions the Add Video dialog offers.
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi"];

/// Adds the video at `path` (ADR-0011): reads it, names it by a fingerprint
/// of the file, and copies it into `media_folder`. With `convert`, the
/// copy waits in the `converting` folder for [`convert_video`](crate::video::convert::convert_video); without, it
/// is kept as it is. `known` looks up a video already added from the same
/// file: if its file is there, nothing is copied again. Reads the whole
/// file: call it off the UI thread.
pub fn add_video(
    path: &Path,
    media_folder: &Path,
    convert: bool,
    known: impl Fn(&MediaId) -> Option<StoredMedia>,
) -> Result<StoredMedia, MediaError> {
    let probe = probe(path)?;
    add_media(
        path,
        media_folder,
        convert,
        known,
        (
            MediaKind::Video,
            probe.width,
            probe.height,
            probe.duration_ms,
        ),
    )
}

/// File extensions of sounds that can be added (ADR-0012).
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aif", "aiff", "wma",
];

/// Adds the sound at `path` (ADR-0012), as [`add_video`] adds a video: named
/// by a fingerprint and copied into `media_folder`'s `sounds` folder,
/// waiting in its `converting` folder for [`convert_video`](crate::video::convert::convert_video) with `convert`. Reads the
/// whole file: call it off the UI thread.
pub fn add_audio(
    path: &Path,
    media_folder: &Path,
    convert: bool,
    known: impl Fn(&MediaId) -> Option<StoredMedia>,
) -> Result<StoredMedia, MediaError> {
    let probe = probe_audio(path)?;
    add_media(
        path,
        media_folder,
        convert,
        known,
        (MediaKind::Audio, 0, 0, probe.duration_ms),
    )
}

/// Copies a video or sound into the media folder (see [`add_video`]):
/// `details` are its kind, width, height and length.
fn add_media(
    path: &Path,
    media_folder: &Path,
    convert: bool,
    known: impl Fn(&MediaId) -> Option<StoredMedia>,
    (kind, width, height, duration_ms): (MediaKind, u32, u32, u64),
) -> Result<StoredMedia, MediaError> {
    let id = fingerprint(path)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(mut stored) = known(&id)
        && media_folder.join(&stored.file).is_file()
    {
        if stored.name.is_empty() {
            stored.name = name;
        }
        return Ok(stored);
    }
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .filter(|extension| !extension.is_empty())
        .unwrap_or_else(|| "media".into());
    let folder = kind.folder();
    let (file, state) = if convert {
        (
            format!("{folder}/{CONVERTING_FOLDER}/{}.{extension}", id.as_str()),
            MediaState::Converting,
        )
    } else {
        (
            format!("{folder}/{}.{extension}", id.as_str()),
            MediaState::Original,
        )
    };
    copy_into(path, &media_folder.join(&file))?;
    Ok(StoredMedia {
        id,
        width,
        height,
        duration_ms,
        file,
        state,
        name,
        kind,
    })
}

/// Copies a file into the media folder, under a temporary name first (so a
/// half-copied file is never taken for a video).
fn copy_into(from: &Path, to: &Path) -> Result<(), MediaError> {
    let io = |source| MediaError::Io {
        path: to.to_path_buf(),
        source,
    };
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let partial = to.with_extension("partial");
    std::fs::copy(from, &partial)
        .and_then(|_| std::fs::rename(&partial, to))
        .map_err(|source| {
            let _ = std::fs::remove_file(&partial);
            io(source)
        })
}

/// The video's name: a fingerprint of the whole stored file, read in
/// pieces.
fn fingerprint(path: &Path) -> Result<MediaId, MediaError> {
    let io = |source| MediaError::Io {
        path: PathBuf::from(path),
        source,
    };
    let mut file = std::fs::File::open(path).map_err(io)?;
    let mut hasher = MediaHasher::default();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer).map_err(io)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finish())
}

#[cfg(test)]
#[path = "../../tests/unit/video/add.rs"]
mod tests;
