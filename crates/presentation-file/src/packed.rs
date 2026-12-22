//! Libraries with their videos and sounds inside.

use crate::container::format::{ENCODING_STORED, KIND_VIDEO};
use crate::container::reading::{Container, read_container};
use crate::container::writing::{container_header, memory_sections};
use crate::error::FileError;
use model::{StoredImage, StoredMedia};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// A sound packed in a file (ADR-0012): what the database records about it,
/// and the file's bytes (small: AAC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedSound {
    /// Its record; `file` is its name in the media folder.
    pub media: StoredMedia,
    /// The sound file.
    pub bytes: Vec<u8>,
}

/// A font file packed in a file (ADR-0002): its name, such as
/// `Avenir.ttc`, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedFont {
    /// The file's name where it came from, kept when it is added to the
    /// library's fonts folder.
    pub name: String,
    /// The font file.
    pub bytes: Vec<u8>,
}

/// What a file carries besides its data: the pictures (ADR-0009), sounds
/// (ADR-0012) and fonts (ADR-0002) it uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attachments {
    /// Its pictures.
    pub images: Vec<StoredImage>,
    /// Its sounds.
    pub sounds: Vec<PackedSound>,
    /// Its fonts that aren't bundled.
    pub fonts: Vec<PackedFont>,
}

/// A video packed in a library file (ADR-0004): what the database records
/// about it, and its poster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedVideo {
    /// Its record; `file` is its name in the media folder it came from.
    pub media: StoredMedia,
    /// Its poster (ADR-0011), if it had one.
    pub poster: Option<StoredImage>,
}

/// Writes a container with videos (ADR-0004), a piece at a time.
pub(crate) fn save_packed<T: Serialize>(
    path: &Path,
    magic: &[u8; 8],
    value: &T,
    attachments: &Attachments,
    videos: &[(PackedVideo, PathBuf)],
) -> Result<(), FileError> {
    let io_error = |file: &Path| {
        let file = file.to_path_buf();
        move |source| FileError::Io { path: file, source }
    };
    let packed: Vec<PackedVideo> = videos.iter().map(|(video, _)| video.clone()).collect();
    let sections = memory_sections(value, attachments, &packed)?;
    let mut entries: Vec<(u16, u16, u64)> = sections
        .iter()
        .map(|(kind, encoding, bytes)| (*kind, *encoding, bytes.len() as u64))
        .collect();
    for (_, file) in videos {
        let length = std::fs::metadata(file).map_err(io_error(file))?.len();
        entries.push((KIND_VIDEO, ENCODING_STORED, length));
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".saving");
    let temporary = PathBuf::from(temporary);
    let written = (|| -> Result<(), FileError> {
        let output = std::fs::File::create(&temporary).map_err(io_error(&temporary))?;
        let mut output = std::io::BufWriter::new(output);
        output
            .write_all(&container_header(magic, &entries))
            .map_err(io_error(&temporary))?;
        for (_, _, section) in &sections {
            output.write_all(section).map_err(io_error(&temporary))?;
        }
        for ((_, file), (_, _, length)) in videos.iter().zip(&entries[sections.len()..]) {
            let input = std::fs::File::open(file).map_err(io_error(file))?;
            // Exactly the length in the table, even if the file changed.
            let copied = std::io::copy(&mut input.take(*length), &mut output)
                .map_err(io_error(&temporary))?;
            if copied != *length {
                return Err(FileError::Encode(format!(
                    "{} changed while it was exported",
                    file.display()
                )));
            }
        }
        output
            .into_inner()
            .map_err(|error| error.into_error())
            .and_then(|file| file.sync_all())
            .map_err(io_error(&temporary))?;
        std::fs::rename(&temporary, path).map_err(io_error(path))
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// An opened file with videos (`.oplib`, `.opb`): its data, pictures,
/// sounds and fonts, and the videos packed in it, which are copied out one
/// at a time with [`PackedFile::copy_video`].
#[derive(Debug)]
pub struct PackedFile<T> {
    /// The library, or the presentation.
    pub data: T,
    /// Its pictures, sounds and fonts.
    pub attachments: Attachments,
    /// The videos its slides use (ADR-0004).
    pub videos: Vec<PackedVideo>,
    pub(crate) path: PathBuf,
    video_ranges: Vec<(u64, u64)>,
}

impl<T> PackedFile<T> {
    /// Copies video `index` (of [`Self::videos`]) out of the file to `to`,
    /// a piece at a time: under a temporary name first, so a cut-short copy
    /// is never taken for the video. Slow for big videos: call it off the
    /// UI thread.
    pub fn copy_video(&self, index: usize, to: &Path) -> Result<(), FileError> {
        let &(offset, length) = self
            .video_ranges
            .get(index)
            .ok_or_else(|| FileError::Damaged(format!("there is no video {index}")))?;
        let io_error = |file: &Path| {
            let file = file.to_path_buf();
            move |source| FileError::Io { path: file, source }
        };
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(io_error(folder))?;
        }
        let mut partial = to.as_os_str().to_owned();
        partial.push(".partial");
        let partial = PathBuf::from(partial);
        let copied = (|| -> Result<(), FileError> {
            let mut input = std::fs::File::open(&self.path).map_err(io_error(&self.path))?;
            input
                .seek(SeekFrom::Start(offset))
                .map_err(io_error(&self.path))?;
            let mut output = std::fs::File::create(&partial).map_err(io_error(&partial))?;
            let copied =
                std::io::copy(&mut input.take(length), &mut output).map_err(io_error(&partial))?;
            if copied != length {
                return Err(FileError::Damaged("a video is cut off".into()));
            }
            std::fs::rename(&partial, to).map_err(io_error(to))
        })();
        if copied.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        copied
    }
}

pub(crate) fn load_packed<T: DeserializeOwned>(
    path: &Path,
    magic: &[u8; 8],
    wrong_file: FileError,
) -> Result<PackedFile<T>, FileError> {
    let io_error = |source| FileError::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut file = std::fs::File::open(path).map_err(io_error)?;
    let length = file.metadata().map_err(io_error)?.len();
    let container: Container<T> = read_container(&mut file, length, magic, wrong_file)?;
    Ok(PackedFile {
        data: container.value,
        attachments: container.attachments,
        videos: container.videos,
        path: path.to_path_buf(),
        video_ranges: container.video_ranges,
    })
}

#[cfg(test)]
#[path = "../tests/unit/packed.rs"]
mod tests;
