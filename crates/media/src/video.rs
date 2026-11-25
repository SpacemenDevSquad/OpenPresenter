//! Adding a video (ADR-0037): reading its size and length with GStreamer,
//! naming it by a fingerprint of its bytes, and copying it once into the
//! media folder. Converting to H.264 comes in a later step of Phase 9; for
//! now the file is kept as it is.

use crate::MediaError;
use model::{MediaHasher, MediaId, StoredMedia};
use std::io::Read;
use std::path::Path;

/// File extensions the Add Video dialog offers.
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi"];

/// How long reading a video's details may take before giving up.
const DISCOVER_TIMEOUT_SECONDS: u64 = 15;

/// Adds the video at `path`: reads its size and length, works out its name,
/// and copies it into `media_folder` as `<name>.<extension>` (unless a copy
/// is there already). Slow for big files (it reads them whole): call it
/// off the UI thread.
pub fn import_video(path: &Path, media_folder: &Path) -> Result<StoredMedia, MediaError> {
    let (width, height, duration_ms) = probe(path)?;
    let id = fingerprint(path)?;
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .filter(|extension| !extension.is_empty())
        .unwrap_or_else(|| "video".into());
    let file = format!("{}.{extension}", id.as_str());
    let destination = media_folder.join(&file);
    if !destination.exists() {
        std::fs::create_dir_all(media_folder).map_err(|source| MediaError::Io {
            path: media_folder.to_path_buf(),
            source,
        })?;
        // Copied under a temporary name first, so a half-copied file is
        // never taken for the video.
        let partial = media_folder.join(format!("{file}.partial"));
        std::fs::copy(path, &partial)
            .and_then(|_| std::fs::rename(&partial, &destination))
            .map_err(|source| {
                let _ = std::fs::remove_file(&partial);
                MediaError::Io {
                    path: destination.clone(),
                    source,
                }
            })?;
    }
    Ok(StoredMedia {
        id,
        width,
        height,
        duration_ms,
        file,
    })
}

/// The video's width, height and length (milliseconds), from GStreamer.
fn probe(path: &Path) -> Result<(u32, u32, u64), MediaError> {
    gstreamer::init().map_err(|error| MediaError::Convert(error.to_string()))?;
    let absolute = std::path::absolute(path).map_err(|source| MediaError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let uri = gstreamer::glib::filename_to_uri(&absolute, None)
        .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
    let discoverer = gstreamer_pbutils::Discoverer::new(gstreamer::ClockTime::from_seconds(
        DISCOVER_TIMEOUT_SECONDS,
    ))
    .map_err(|error| MediaError::Convert(error.to_string()))?;
    let info = discoverer
        .discover_uri(&uri)
        .map_err(|error| MediaError::NotAVideo(error.to_string()))?;
    let stream = info
        .video_streams()
        .into_iter()
        .next()
        .ok_or_else(|| MediaError::NotAVideo("it has no video".into()))?;
    let duration_ms = info.duration().map_or(0, |duration| duration.mseconds());
    Ok((stream.width(), stream.height(), duration_ms))
}

/// The video's name: a fingerprint of the whole file, read in pieces.
fn fingerprint(path: &Path) -> Result<MediaId, MediaError> {
    let io = |source| MediaError::Io {
        path: path.to_path_buf(),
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
