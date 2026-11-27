//! # OpenPresenter presentation files (`.opp`) and library files (`.oplib`)
//!
//! Reads and writes OpenPresenter's own file type: one self-contained file
//! per presentation, as small as possible, so it is easy to send to other
//! people. The format is described in ADR-0006:
//!
//! ```text
//! "OPENPRES" | format version u16 | section count u16 | section table | section bytes
//! ```
//!
//! There is one section: the [`model::Presentation`], encoded with
//! `postcard` and compressed with Brotli at its highest quality. Later
//! versions add sections for images and video, stored as-is.
//!
//! Format 2 (ADR-0009, v0.4.0) has slides made of styled text boxes and a
//! slide size per deck. Format 3 (ADR-0015) adds section labels to slides.
//! Format 4 (ADR-0016) adds song details to decks: author, copyright and
//! CCLI number. Format 5 (ADR-0017, ADR-0019) adds styled parts of text
//! boxes, vertical alignment and disabled slides.
//! Until OpenPresenter 1.0, files of an older format are not converted:
//! they give [`FileError::OlderVersion`].
//!
//! Library files (`.oplib`, ADR-0008) use the same container with their own
//! magic, `OPENPLIB`, and a [`model::Library`] as the data. Since format 16
//! (ADR-0050) they also carry the videos their decks use: a list of them
//! ([`PackedVideo`]), then each video file's bytes as they are, in a
//! section of its own. Those are written and read a piece at a time
//! ([`save_library`], [`LibraryFile::copy_video`]), so a library with
//! gigabytes of video never has to fit in memory.
//!
//! Since format 18 (ADR-0056), sounds travel inside `.opp`, `.opd` and
//! `.oplib` files as pictures do: each with its record and bytes, in one
//! section. Videos never do: they go in bundles and libraries only.
//!
//! Since format 19 (Phase 10, ADR-0060), elements can be turned
//! (`model::Frame::rotation`); since format 20 (ADR-0061), slides can have
//! triangles, stars and hearts (`model::Element::Shape`); since format 21
//! (ADR-0063), elements can be hidden; since format 22 (ADR-0073), slides
//! can show a camera; since format 23 (ADR-0076), a live input is a camera,
//! a sound input or a display (`model::Element::LiveInput`); since format
//! 24 (ADR-0077), pictures, videos and live pictures can be cropped.
//!
//! Playlist bundles (`.opb`, ADR-0052) are a presentation with its pictures
//! and videos, packed like a library (magic `OPENPBND`), to take a whole
//! playlist to another computer. They are only read, never saved to.
//!
//! Deck files (`.opd`, ADR-0020) hold one library deck to share: magic
//! `OPENPDCK`, a [`model::LibraryDeck`] as the data.
//!
//! (Text imports are in the `import-text` crate, ADR-0022.)
//!
//! ## Boundaries
//!
//! - Converts between files and `model` types. No UI, no rendering.
//! - Used by the operator only. The output engine never opens files
//!   (ADR-0005).

use model::{
    ImageId, Item, Library, LibraryDeck, Presentation, SlideSize, StoredImage, StoredMedia,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// File extension, without the dot.
pub const EXTENSION: &str = "opp";

/// The format version this build reads and writes, for both `.opp` and
/// `.oplib` files.
pub const FORMAT_VERSION: u16 = 24;

/// File extension of library files, without the dot.
pub const LIBRARY_EXTENSION: &str = "oplib";

/// File extension of deck files (one library deck, ADR-0020), without the
/// dot.
pub const DECK_EXTENSION: &str = "opd";

/// First bytes of every `.opp` file.
const MAGIC: &[u8; 8] = b"OPENPRES";

/// First bytes of every `.oplib` file (ADR-0008).
const LIBRARY_MAGIC: &[u8; 8] = b"OPENPLIB";

/// File extension of playlist bundles (ADR-0052), without the dot.
pub const BUNDLE_EXTENSION: &str = "opb";

/// First bytes of every `.opb` bundle (ADR-0052).
const BUNDLE_MAGIC: &[u8; 8] = b"OPENPBND";

/// First bytes of every `.opd` file (ADR-0020).
const DECK_MAGIC: &[u8; 8] = b"OPENPDCK";

/// Size of the fixed header before the section table.
const HEADER_SIZE: usize = 12;

/// Section kind: the pictures the data uses (ADR-0023).
const KIND_IMAGES: u16 = 2;

/// Section kind: the list of videos packed in the file (ADR-0050), in the
/// order of their [`KIND_VIDEO`] sections.
const KIND_VIDEOS: u16 = 3;

/// Section kind: one video file's bytes, stored as they are (H.264 is
/// compressed already).
const KIND_VIDEO: u16 = 4;

/// Section kind: the sounds the data uses (ADR-0056), with their bytes,
/// stored as they are (AAC is compressed already). Sounds travel inside
/// files like pictures; videos only in bundles and libraries.
const KIND_SOUNDS: u16 = 5;

/// Size of one section table entry.
const SECTION_ENTRY_SIZE: usize = 24;

/// Section kind: the file's data (the presentation, or the library).
const KIND_DATA: u16 = 1;

/// Section encoding: stored as-is.
const ENCODING_STORED: u16 = 0;

/// Section encoding: Brotli-compressed.
const ENCODING_BROTLI: u16 = 1;

/// Brotli quality: 11 is the highest (smallest file, slowest to save).
const BROTLI_QUALITY: u32 = 11;

/// Brotli window: 2^24 bytes = 16 MB, the largest standard window.
const BROTLI_WINDOW_BITS: u32 = 24;

/// Largest presentation section accepted after decompression. Text-only
/// presentations are kilobytes; this only stops a damaged or malicious file
/// from expanding until memory runs out.
const MAX_PRESENTATION_BYTES: u64 = 256 * 1024 * 1024;

/// Problems reading, writing or importing files.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    /// The file couldn't be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// The file doesn't start like an `.opp` file.
    #[error("this is not an OpenPresenter presentation (.opp) file")]
    NotAPresentation,
    /// The file doesn't start like an `.oplib` file.
    #[error("this is not an OpenPresenter library (.oplib) file")]
    NotALibrary,
    /// The file doesn't start like an `.opb` bundle.
    #[error("this is not an OpenPresenter playlist bundle (.opb) file")]
    NotABundle,
    /// The file doesn't start like an `.opd` file.
    #[error("this is not an OpenPresenter deck (.opd) file")]
    NotADeck,
    /// The file was saved by a newer OpenPresenter.
    #[error(
        "this file was saved by a newer OpenPresenter (file format {found}); \
         this version reads format {FORMAT_VERSION}. Please update OpenPresenter"
    )]
    NewerVersion {
        /// The file's format version.
        found: u16,
    },
    /// The file was saved by an older OpenPresenter whose format this
    /// version no longer reads (before 1.0, old formats aren't converted).
    #[error(
        "this file was saved by an older test version of OpenPresenter \
         (file format {found}); this version reads format {FORMAT_VERSION} only"
    )]
    OlderVersion {
        /// The file's format version.
        found: u16,
    },
    /// The file is damaged or incomplete.
    #[error("the file is damaged: {0}")]
    Damaged(String),
    /// The data couldn't be encoded.
    #[error("could not encode the file: {0}")]
    Encode(String),
}

/// Encodes a presentation and the pictures its slides use as the bytes of
/// a `.opp` file.
pub fn encode(
    presentation: &Presentation,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    encode_container(MAGIC, presentation, images, sounds)
}

/// Reads a presentation and its pictures from the bytes of a `.opp` file.
pub fn decode(
    bytes: &[u8],
) -> Result<(Presentation, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_container(MAGIC, bytes, FileError::NotAPresentation)
}

/// Saves a presentation with its pictures. Writes a temporary file next to
/// `path` and renames it over the old one, so a crash never leaves half a
/// file.
pub fn save(
    path: &Path,
    presentation: &Presentation,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<(), FileError> {
    write_atomically(path, &encode(presentation, images, sounds)?)
}

/// Opens a presentation file: the presentation and its pictures.
pub fn load(path: &Path) -> Result<(Presentation, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode(&read_file(path)?)
}

/// Encodes a whole library and its pictures as the bytes of a `.oplib`
/// file (ADR-0008).
pub fn encode_library(
    library: &Library,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    encode_container(LIBRARY_MAGIC, library, images, sounds)
}

/// Reads a library and its pictures from the bytes of a `.oplib` file.
pub fn decode_library(
    bytes: &[u8],
) -> Result<(Library, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_container(LIBRARY_MAGIC, bytes, FileError::NotALibrary)
}

/// A sound packed in a file (ADR-0056): what the database records about it,
/// and the file's bytes (small: AAC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedSound {
    /// Its record; `file` is its name in the media folder.
    pub media: StoredMedia,
    /// The sound file.
    pub bytes: Vec<u8>,
}

/// A video packed in a library file (ADR-0050): what the database records
/// about it, and its poster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedVideo {
    /// Its record; `file` is its name in the media folder it came from.
    pub media: StoredMedia,
    /// Its poster (ADR-0044), if it had one.
    pub poster: Option<StoredImage>,
}

/// Exports a library to a `.oplib` file with its pictures and the videos
/// its decks use (ADR-0050): each video with the file it is copied from.
/// The videos are copied in as they are, a piece at a time, so a library
/// with gigabytes of video never has to fit in memory. Written to a
/// temporary file first, like [`save`]. Slow with videos: call it off the
/// UI thread.
pub fn save_library(
    path: &Path,
    library: &Library,
    images: &[StoredImage],
    sounds: &[PackedSound],
    videos: &[(PackedVideo, PathBuf)],
) -> Result<(), FileError> {
    save_packed(path, LIBRARY_MAGIC, library, (images, sounds), videos)
}

/// Exports a playlist as a bundle (`.opb`, ADR-0052): the presentation,
/// its pictures and the videos its slides use, each video with the file it
/// is copied from, written like [`save_library`]. Slow with videos: call it
/// off the UI thread.
pub fn save_bundle(
    path: &Path,
    presentation: &Presentation,
    images: &[StoredImage],
    sounds: &[PackedSound],
    videos: &[(PackedVideo, PathBuf)],
) -> Result<(), FileError> {
    save_packed(path, BUNDLE_MAGIC, presentation, (images, sounds), videos)
}

/// Writes a container with videos (ADR-0050), a piece at a time.
fn save_packed<T: Serialize>(
    path: &Path,
    magic: &[u8; 8],
    value: &T,
    (images, sounds): (&[StoredImage], &[PackedSound]),
    videos: &[(PackedVideo, PathBuf)],
) -> Result<(), FileError> {
    let io_error = |file: &Path| {
        let file = file.to_path_buf();
        move |source| FileError::Io { path: file, source }
    };
    let packed: Vec<PackedVideo> = videos.iter().map(|(video, _)| video.clone()).collect();
    let sections = memory_sections(value, images, sounds, &packed)?;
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

/// An opened file with videos (`.oplib`, `.opb`): its data and pictures,
/// and the videos packed in it, which are copied out one at a time with
/// [`PackedFile::copy_video`].
#[derive(Debug)]
pub struct PackedFile<T> {
    /// The library, or the presentation.
    pub data: T,
    /// Its pictures.
    pub images: Vec<StoredImage>,
    /// Its sounds (ADR-0056).
    pub sounds: Vec<PackedSound>,
    /// The videos its slides use (ADR-0050).
    pub videos: Vec<PackedVideo>,
    path: PathBuf,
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

/// Opens a `.oplib` library file: reads its library, pictures and list of
/// videos, not the videos themselves.
pub fn load_library(path: &Path) -> Result<LibraryFile, FileError> {
    load_packed(path, LIBRARY_MAGIC, FileError::NotALibrary)
}

/// An opened `.oplib` file.
pub type LibraryFile = PackedFile<Library>;

/// An opened `.opb` bundle (ADR-0052).
pub type BundleFile = PackedFile<Presentation>;

/// Opens a playlist bundle (`.opb`, ADR-0052): reads its presentation,
/// pictures and list of videos, not the videos themselves. A bundle is
/// read-only: it opens as a new playlist, saved elsewhere as `.opp`.
pub fn load_bundle(path: &Path) -> Result<BundleFile, FileError> {
    load_packed(path, BUNDLE_MAGIC, FileError::NotABundle)
}

fn load_packed<T: DeserializeOwned>(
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
        images: container.images,
        sounds: container.sounds,
        videos: container.videos,
        path: path.to_path_buf(),
        video_ranges: container.video_ranges,
    })
}

/// Encodes one library deck and its pictures as the bytes of a `.opd` file
/// (ADR-0020): its title, category, size, fade, song details and slides.
pub fn encode_deck(
    deck: &LibraryDeck,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    encode_container(DECK_MAGIC, deck, images, sounds)
}

/// Reads a deck and its pictures from the bytes of a `.opd` file.
pub fn decode_deck(
    bytes: &[u8],
) -> Result<(LibraryDeck, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_container(DECK_MAGIC, bytes, FileError::NotADeck)
}

/// Exports a deck to a `.opd` file, atomically like [`save`].
pub fn save_deck(
    path: &Path,
    deck: &LibraryDeck,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<(), FileError> {
    write_atomically(path, &encode_deck(deck, images, sounds)?)
}

/// Opens a `.opd` deck file.
pub fn load_deck(
    path: &Path,
) -> Result<(LibraryDeck, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    decode_deck(&read_file(path)?)
}

/// A section to write: its kind, encoding and bytes.
type Section = (u16, u16, Vec<u8>);

/// The sections every container has: the data (postcard, then Brotli), the
/// pictures if any (stored: WebP and GIF are compressed already,
/// ADR-0023), and the list of videos if any (ADR-0050).
fn memory_sections<T: Serialize>(
    value: &T,
    images: &[StoredImage],
    sounds: &[PackedSound],
    videos: &[PackedVideo],
) -> Result<Vec<Section>, FileError> {
    let encode_error = |error: &dyn std::fmt::Display| FileError::Encode(error.to_string());
    let data = postcard::to_stdvec(value).map_err(|error| encode_error(&error))?;
    let mut sections = vec![(
        KIND_DATA,
        ENCODING_BROTLI,
        compress(&data).map_err(|error| encode_error(&error))?,
    )];
    if !images.is_empty() {
        let images = postcard::to_stdvec(images).map_err(|error| encode_error(&error))?;
        sections.push((KIND_IMAGES, ENCODING_STORED, images));
    }
    if !sounds.is_empty() {
        let sounds = postcard::to_stdvec(sounds).map_err(|error| encode_error(&error))?;
        sections.push((KIND_SOUNDS, ENCODING_STORED, sounds));
    }
    if !videos.is_empty() {
        let videos = postcard::to_stdvec(videos).map_err(|error| encode_error(&error))?;
        sections.push((KIND_VIDEOS, ENCODING_STORED, videos));
    }
    Ok(sections)
}

/// The header and section table for sections of these kinds, encodings
/// and lengths, laid out one after another after the table.
fn container_header(magic: &[u8; 8], entries: &[(u16, u16, u64)]) -> Vec<u8> {
    let table_end = (HEADER_SIZE + entries.len() * SECTION_ENTRY_SIZE) as u64;
    let mut bytes = Vec::with_capacity(table_end as usize);
    bytes.extend_from_slice(magic);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = table_end;
    for (kind, encoding, length) in entries {
        bytes.extend_from_slice(&kind.to_le_bytes());
        bytes.extend_from_slice(&encoding.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&length.to_le_bytes());
        offset += length;
    }
    bytes
}

/// Writes the container from ADR-0006 into memory: header, data section,
/// pictures.
fn encode_container<T: Serialize>(
    magic: &[u8; 8],
    value: &T,
    images: &[StoredImage],
    sounds: &[PackedSound],
) -> Result<Vec<u8>, FileError> {
    let sections = memory_sections(value, images, sounds, &[])?;
    let entries: Vec<(u16, u16, u64)> = sections
        .iter()
        .map(|(kind, encoding, bytes)| (*kind, *encoding, bytes.len() as u64))
        .collect();
    let mut bytes = container_header(magic, &entries);
    for (_, _, section) in &sections {
        bytes.extend_from_slice(section);
    }
    Ok(bytes)
}

/// What a container holds.
struct Container<T> {
    value: T,
    images: Vec<StoredImage>,
    sounds: Vec<PackedSound>,
    videos: Vec<PackedVideo>,
    /// Where each video's bytes are in the file (offset, length), in the
    /// order of `videos`.
    video_ranges: Vec<(u64, u64)>,
}

/// Reads the container from ADR-0006 from `reader` (`length` bytes long).
/// Video sections aren't read, only found: copy them with
/// [`LibraryFile::copy_video`]. `wrong_file` is returned when the magic
/// doesn't match (a different kind of file).
fn read_container<T: DeserializeOwned>(
    reader: &mut (impl Read + Seek),
    length: u64,
    magic: &[u8; 8],
    wrong_file: FileError,
) -> Result<Container<T>, FileError> {
    let damaged = FileError::Damaged;
    if length < HEADER_SIZE as u64 {
        return Err(wrong_file);
    }
    let header = read_at(reader, 0, HEADER_SIZE as u64)?;
    if &header[..8] != magic {
        return Err(wrong_file);
    }
    let version = read_u16(&header, 8);
    if version > FORMAT_VERSION {
        return Err(FileError::NewerVersion { found: version });
    }
    if version == 0 {
        return Err(damaged("format version 0".into()));
    }
    if version < FORMAT_VERSION {
        return Err(FileError::OlderVersion { found: version });
    }
    let section_count = usize::from(read_u16(&header, 10));
    let table_size = (section_count * SECTION_ENTRY_SIZE) as u64;
    if length < HEADER_SIZE as u64 + table_size {
        return Err(damaged("the section table is cut off".into()));
    }
    let table = read_at(reader, HEADER_SIZE as u64, table_size)?;

    let mut value = None;
    let mut images: Option<Vec<StoredImage>> = None;
    let mut videos: Option<Vec<PackedVideo>> = None;
    let mut sounds: Option<Vec<PackedSound>> = None;
    let mut video_ranges = Vec::new();
    for index in 0..section_count {
        let entry = index * SECTION_ENTRY_SIZE;
        let kind = read_u16(&table, entry);
        let encoding = read_u16(&table, entry + 2);
        let reserved = read_u32(&table, entry + 4);
        let offset = read_u64(&table, entry + 8);
        let size = read_u64(&table, entry + 16);
        if reserved != 0 {
            return Err(damaged(format!("section {index} has unexpected data")));
        }
        if offset.checked_add(size).is_none_or(|end| end > length) {
            return Err(damaged(format!("section {index} is cut off")));
        }
        match kind {
            KIND_DATA if value.is_none() => {
                let section = read_at(reader, offset, size)?;
                let data = match encoding {
                    ENCODING_BROTLI => decompress(&section)?,
                    ENCODING_STORED => section,
                    other => {
                        return Err(damaged(format!(
                            "unknown encoding {other} in section {index}"
                        )));
                    }
                };
                let decoded: T = postcard::from_bytes(&data)
                    .map_err(|error| damaged(format!("the data can't be read ({error})")))?;
                value = Some(decoded);
            }
            KIND_DATA => return Err(damaged("two data sections".into())),
            KIND_IMAGES if images.is_none() && encoding == ENCODING_STORED => {
                let section = read_at(reader, offset, size)?;
                let read: Vec<StoredImage> = postcard::from_bytes(&section)
                    .map_err(|error| damaged(format!("the pictures can't be read ({error})")))?;
                // A picture's name is the fingerprint of its bytes: one that
                // doesn't match is damaged.
                if let Some(bad) = read
                    .iter()
                    .find(|image| ImageId::of(&image.bytes) != image.id)
                {
                    return Err(damaged(format!("picture {} is damaged", bad.id.as_str())));
                }
                images = Some(read);
            }
            KIND_IMAGES => return Err(damaged("an unexpected pictures section".into())),
            KIND_VIDEOS if videos.is_none() && encoding == ENCODING_STORED => {
                let section = read_at(reader, offset, size)?;
                videos = Some(postcard::from_bytes(&section).map_err(|error| {
                    damaged(format!("the list of videos can't be read ({error})"))
                })?);
            }
            KIND_VIDEOS => return Err(damaged("an unexpected videos section".into())),
            KIND_SOUNDS if sounds.is_none() && encoding == ENCODING_STORED => {
                let section = read_at(reader, offset, size)?;
                sounds = Some(
                    postcard::from_bytes(&section)
                        .map_err(|error| damaged(format!("the sounds can't be read ({error})")))?,
                );
            }
            KIND_SOUNDS => return Err(damaged("an unexpected sounds section".into())),
            KIND_VIDEO if encoding == ENCODING_STORED => video_ranges.push((offset, size)),
            other => return Err(damaged(format!("unknown section kind {other}"))),
        }
    }
    let value = value.ok_or_else(|| damaged("no data section".into()))?;
    let videos = videos.unwrap_or_default();
    if videos.len() != video_ranges.len() {
        return Err(damaged("the videos don't match their list".into()));
    }
    Ok(Container {
        value,
        images: images.unwrap_or_default(),
        sounds: sounds.unwrap_or_default(),
        videos,
        video_ranges,
    })
}

/// Reads `size` bytes at `offset`.
fn read_at(reader: &mut (impl Read + Seek), offset: u64, size: u64) -> Result<Vec<u8>, FileError> {
    let size =
        usize::try_from(size).map_err(|_| FileError::Damaged("a section is too large".into()))?;
    let mut bytes = vec![0; size];
    reader
        .seek(SeekFrom::Start(offset))
        .and_then(|_| reader.read_exact(&mut bytes))
        .map_err(|error| FileError::Damaged(format!("a section can't be read ({error})")))?;
    Ok(bytes)
}

/// What a file holds besides its data (ADR-0023, ADR-0056): the pictures
/// and sounds it uses.
pub type Attachments = (Vec<StoredImage>, Vec<PackedSound>);

/// Reads the container from bytes in memory: the data, its pictures and
/// its sounds.
fn decode_container<T: DeserializeOwned>(
    magic: &[u8; 8],
    bytes: &[u8],
    wrong_file: FileError,
) -> Result<(T, Vec<StoredImage>, Vec<PackedSound>), FileError> {
    let container = read_container(
        &mut std::io::Cursor::new(bytes),
        bytes.len() as u64,
        magic,
        wrong_file,
    )?;
    Ok((container.value, container.images, container.sounds))
}

fn read_file(path: &Path) -> Result<Vec<u8>, FileError> {
    std::fs::read(path).map_err(|source| FileError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes a temporary file next to `path` and renames it over the old one,
/// so a crash never leaves half a file.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let io_error = |source| FileError::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".saving");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, bytes).map_err(io_error)?;
    std::fs::rename(&temporary, path).map_err(|source| {
        let _ = std::fs::remove_file(&temporary);
        io_error(source)
    })
}

/// Makes an item from plain text, with slides of `size`: a blank line
/// starts a new slide.
pub fn item_from_text(title: impl Into<String>, text: &str, size: SlideSize) -> Item {
    Item::deck(title, size, model::slides_from_text(text, size))
}

fn compress(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut compressed = Vec::new();
    {
        let mut writer = brotli::CompressorWriter::new(
            &mut compressed,
            4096,
            BROTLI_QUALITY,
            BROTLI_WINDOW_BITS,
        );
        writer.write_all(data)?;
        writer.flush()?;
    }
    Ok(compressed)
}

fn decompress(compressed: &[u8]) -> Result<Vec<u8>, FileError> {
    let mut data = Vec::new();
    brotli::Decompressor::new(compressed, 4096)
        .take(MAX_PRESENTATION_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|error| FileError::Damaged(format!("decompression failed ({error})")))?;
    if data.len() as u64 > MAX_PRESENTATION_BYTES {
        return Err(FileError::Damaged(
            "the presentation data is unreasonably large".into(),
        ));
    }
    Ok(data)
}

fn read_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    let mut buffer = [0; 4];
    buffer.copy_from_slice(&bytes[at..at + 4]);
    u32::from_le_bytes(buffer)
}

fn read_u64(bytes: &[u8], at: usize) -> u64 {
    let mut buffer = [0; 8];
    buffer.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Color, Element, Frame, Rectangle, Slide, StrokeStyle, TextAlignment, TextBox};

    const AMAZING_GRACE: &str = include_str!("../../../docs/samples/amazing-grace.txt");

    /// A slide using every element and setting.
    fn styled_slide(size: SlideSize) -> Slide {
        let mut slide = Slide::default();
        let mut picture = model::ImageBox::new_on(size, sample_image().id, 580, 580);
        picture.corner_radius = 16;
        // Turned (ADR-0060).
        picture.frame.rotation = 30;
        slide.elements.push(Element::Image(picture));
        let mut video = model::VideoBox::new_on(
            size,
            model::MediaId::from_hex(&"0f".repeat(16)).expect("hex"),
            1920,
            1080,
        );
        video.looping = true;
        video.brightness = 70;
        video.volume = 80;
        video.start_ms = 1_500;
        video.end_ms = Some(9_250);
        video.skips = vec![model::VideoSkip {
            start_ms: 3_000,
            end_ms: 4_500,
        }];
        video.class = "background".into();
        slide.elements.push(Element::Video(video));
        // A star (ADR-0061), hidden (ADR-0063).
        let mut star = model::Shape::new_on(size, model::ShapeKind::Star);
        star.hidden = true;
        slide.elements.push(Element::Shape(star));
        // A camera and a sound input (ADR-0076).
        let mut live = model::LiveInputBox::new_on(size);
        live.kind = model::LiveKind::Video;
        live.source = Some(model::InputDevice {
            id: "camera-1".into(),
            name: "Capture Card".into(),
        });
        live.brightness = 60;
        // Cropped (ADR-0077).
        live.crop = model::Crop {
            left: 1000,
            top: 250,
            right: 0,
            bottom: 1250,
        };
        slide.elements.push(Element::LiveInput(live.clone()));
        live.kind = model::LiveKind::Audio;
        live.source = Some(model::InputDevice {
            id: "sound-1".into(),
            name: "Capture Card Audio".into(),
        });
        live.volume = 40;
        slide.elements.push(Element::LiveInput(live));
        // A sound on the slide (ADR-0055).
        let mut sound = model::AudioBox::new_on(
            size,
            model::MediaId::from_hex(&"a0".repeat(16)).expect("hex"),
        );
        sound.looping = true;
        sound.volume = 30;
        slide.elements.push(Element::Audio(sound));
        slide.elements.push(Element::Ellipse(model::Ellipse {
            stroke_width: 4,
            stroke_style: StrokeStyle::Dotted,
            ..model::Ellipse::new_on(size)
        }));
        slide.elements.push(Element::Rectangle(Rectangle {
            frame: Frame {
                x: 0,
                y: 860,
                width: 700,
                height: 180,
                rotation: 0,
            },
            fill: Color::rgba(0x3B, 0x6B, 0xFF, 0x80),
            stroke_width: 6,
            stroke_style: StrokeStyle::Dashed,
            stroke_color: Color::WHITE,
            corner_radius: 24,
            class: "banner".into(),
            hidden: false,
        }));
        slide.elements.push(Element::Text(TextBox::filling(
            size,
            "Welcome!\nPlease find a seat",
        )));
        slide.elements.push(Element::Text(TextBox {
            frame: Frame {
                x: -10,
                y: 900,
                width: 600,
                height: 120,
                rotation: 0,
            },
            text: "Church name\nest. 1890".into(),
            style: model::TextStyle {
                font_family: "Montserrat".into(),
                font_size: 48,
                autosize: true,
                autosize_min: Some(20),
                autosize_max: Some(60),
                weight: 800,
                italic: true,
                underline: true,
                strikethrough: true,
                color: Color::rgb(0x8B, 0x5C, 0xF6),
                alignment: TextAlignment::Justify,
                all_caps: true,
                vertical_alignment: model::VerticalAlignment::Bottom,
            },
            fill: Color::rgba(0, 0, 0, 0x80),
            stroke_width: 3,
            stroke_style: StrokeStyle::Dotted,
            stroke_color: Color::WHITE,
            corner_radius: 12,
            spans: vec![model::TextSpan {
                start: 12,
                end: 21,
                font_size: Some(24),
                italic: Some(false),
                color: Some(Color::WHITE),
                ..Default::default()
            }],
            import_lines: Some(4),
            text_source: Some(model::TextSource::NextSlide),
            class: "lyrics".into(),
            hidden: false,
        }));
        slide.label = Some(model::SlideLabel {
            name: "Welcome".into(),
            color: Color::rgb(0x2E, 0xA0, 0x43),
        });
        slide.disabled = true;
        slide
    }

    /// The presentation stored in `tests/fixtures/amazing-grace-v24.opp`.
    fn sample() -> Presentation {
        let size = SlideSize::STANDARD;
        let mut welcome = Item::deck("Welcome", size, vec![styled_slide(size)]);
        welcome.fade_ms = Some(1500);
        let mut amazing_grace =
            item_from_text("amazing-grace", AMAZING_GRACE, SlideSize::WIDESCREEN);
        amazing_grace.info = model::DeckInfo {
            author: "John Newton".into(),
            copyright: "Public Domain".into(),
            ccli_number: Some(22025),
        };
        Presentation {
            items: vec![
                welcome,
                Item::divider("Sermon", Color::rgba(0x8B, 0x5C, 0xF6, 0xC0)),
                amazing_grace,
            ],
        }
    }

    #[test]
    fn round_trips() {
        let presentation = sample();
        let bytes = encode(&presentation, &[], &[]).expect("encodes");
        assert_eq!(decode(&bytes).expect("decodes").0, presentation);
        assert_eq!(
            decode(&encode(&Presentation::default(), &[], &[]).expect("encodes")).expect("decodes"),
            (Presentation::default(), Vec::new(), Vec::new())
        );
    }

    #[test]
    fn header_matches_adr_0006() {
        let bytes = encode(&sample(), &[], &[]).expect("encodes");
        assert_eq!(&bytes[..8], b"OPENPRES");
        assert_eq!(read_u16(&bytes, 8), 24, "format version");
        assert_eq!(read_u16(&bytes, 10), 1, "one section");
        assert_eq!(read_u16(&bytes, 12), KIND_DATA);
        assert_eq!(read_u16(&bytes, 14), ENCODING_BROTLI);
        assert_eq!(read_u64(&bytes, 20), 36, "data starts after header + table");
        assert_eq!(read_u64(&bytes, 28) as usize, bytes.len() - 36);
    }

    #[test]
    fn compression_makes_text_much_smaller() {
        let presentation = Presentation {
            items: vec![item_from_text(
                "x",
                &AMAZING_GRACE.repeat(20),
                SlideSize::default(),
            )],
        };
        let raw = postcard::to_stdvec(&presentation).expect("encodes").len();
        let file = encode(&presentation, &[], &[]).expect("encodes").len();
        assert!(file * 10 < raw, "file {file} bytes vs raw {raw} bytes");
    }

    /// Files saved today must open in later versions (once 1.0 is out).
    /// The fixture was written by format version 24 and is never regenerated.
    #[test]
    fn opens_the_version_24_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v24.opp");
        let bytes = std::fs::read(path).expect("fixture is committed");
        assert_eq!(
            decode(&bytes).expect("decodes"),
            (sample(), vec![sample_image()], Vec::new())
        );
    }

    /// A stored picture for the tests (the container doesn't read the
    /// picture itself, so any bytes will do).
    fn sample_image() -> StoredImage {
        let bytes = b"RIFF stands in for a WebP picture".to_vec();
        StoredImage {
            id: ImageId::of(&bytes),
            kind: model::ImageKind::WebP,
            width: 580,
            height: 580,
            bytes,
        }
    }

    #[test]
    fn pictures_travel_with_the_file() {
        let images = vec![sample_image()];
        let bytes = encode(&sample(), &images, &[]).expect("encodes");
        assert_eq!(read_u16(&bytes, 10), 2, "a data and a pictures section");
        assert_eq!(
            decode(&bytes).expect("decodes"),
            (sample(), images, Vec::new())
        );
    }

    #[test]
    fn a_damaged_picture_is_reported() {
        let mut image = sample_image();
        image.bytes.push(b'!');
        let bytes = encode(&sample(), &[image], &[]).expect("encodes");
        assert!(matches!(decode(&bytes), Err(FileError::Damaged(_))));
    }

    #[test]
    fn rejects_other_files() {
        assert!(matches!(
            decode(b"PK\x03\x04 a zip file"),
            Err(FileError::NotAPresentation)
        ));
        assert!(matches!(decode(b""), Err(FileError::NotAPresentation)));
    }

    #[test]
    fn rejects_newer_versions() {
        let mut bytes = encode(&sample(), &[], &[]).expect("encodes");
        let newer = FORMAT_VERSION + 1;
        bytes[8..10].copy_from_slice(&newer.to_le_bytes());
        assert!(matches!(
            decode(&bytes),
            Err(FileError::NewerVersion { found }) if found == newer
        ));
    }

    #[test]
    fn rejects_older_versions() {
        let mut bytes = encode(&sample(), &[], &[]).expect("encodes");
        bytes[8..10].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(
            decode(&bytes),
            Err(FileError::OlderVersion { found: 2 })
        ));
        let mut library = encode_library(&sample_library(), &[], &[]).expect("encodes");
        library[8..10].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(
            decode_library(&library),
            Err(FileError::OlderVersion { found: 2 })
        ));
    }

    #[test]
    fn rejects_damaged_files() {
        let good = encode(&sample(), &[], &[]).expect("encodes");

        let truncated = &good[..good.len() - 10];
        assert!(matches!(decode(truncated), Err(FileError::Damaged(_))));

        let mut unknown_kind = good.clone();
        unknown_kind[12..14].copy_from_slice(&9u16.to_le_bytes());
        assert!(matches!(decode(&unknown_kind), Err(FileError::Damaged(_))));

        let mut garbage = good.clone();
        let data_start = 36;
        for byte in &mut garbage[data_start..data_start + 20] {
            *byte ^= 0xA5;
        }
        assert!(matches!(decode(&garbage), Err(FileError::Damaged(_))));

        let mut huge_offset = good;
        huge_offset[20..28].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(matches!(decode(&huge_offset), Err(FileError::Damaged(_))));
    }

    #[test]
    fn save_and_load_through_a_file() {
        let folder = std::env::temp_dir().join(format!("opp-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let path = folder.join("service.opp");
        save(&path, &sample(), &[], &[]).expect("saves");
        assert_eq!(load(&path).expect("loads").0, sample());
        assert!(!folder.join("service.opp.saving").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn sounds_travel_inside_files_like_pictures() {
        let id = model::MediaId::from_hex(&"5d".repeat(16)).expect("hex");
        let sound = PackedSound {
            media: StoredMedia {
                id: id.clone(),
                width: 0,
                height: 0,
                duration_ms: 3_000,
                file: format!("{}.m4a", id.as_str()),
                state: model::MediaState::Converted,
                name: "Chime.mp3".into(),
                kind: model::MediaKind::Audio,
            },
            bytes: (0..5_000u32).map(|n| (n % 251) as u8).collect(),
        };
        let sounds = vec![sound];
        let bytes = encode(&sample(), &[], &sounds).expect("encodes");
        assert_eq!(
            decode(&bytes).expect("decodes"),
            (sample(), Vec::new(), sounds.clone())
        );
        let deck = encode_deck(&sample_library().decks[0], &[], &sounds).expect("encodes");
        assert_eq!(decode_deck(&deck).expect("decodes").2, sounds);
        let library = encode_library(&sample_library(), &[], &sounds).expect("encodes");
        assert_eq!(decode_library(&library).expect("decodes").2, sounds);
    }

    #[test]
    fn a_library_carries_its_videos() {
        let folder = std::env::temp_dir().join(format!("oplib-videos-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        // A stand-in for a video file: its bytes are copied in as they are.
        let bytes: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
        let source = folder.join("video.mp4");
        std::fs::write(&source, &bytes).expect("writes");
        let id = model::MediaId::from_hex(&"5e".repeat(16)).expect("hex");
        let packed = PackedVideo {
            media: StoredMedia {
                id: id.clone(),
                width: 1920,
                height: 1080,
                duration_ms: 4_000,
                file: format!("{}.mp4", id.as_str()),
                state: model::MediaState::Converted,
                name: "Welcome.mp4".into(),
                kind: model::MediaKind::Video,
            },
            poster: None,
        };
        let path = folder.join("Library.oplib");
        let library = sample_library();
        save_library(&path, &library, &[], &[], &[(packed.clone(), source)]).expect("saves");
        assert!(!folder.join("Library.oplib.saving").exists());

        let opened = load_library(&path).expect("opens");
        assert_eq!(opened.data, library);
        assert_eq!(opened.videos, [packed]);
        let copy = folder.join("media").join("copy.mp4");
        opened.copy_video(0, &copy).expect("copies");
        assert_eq!(std::fs::read(&copy).expect("reads"), bytes);
        assert!(opened.copy_video(1, &copy).is_err(), "no such video");

        // A playlist bundle packs the same way (ADR-0052).
        let bundle = folder.join("Sunday.opb");
        let presentation = sample();
        save_bundle(
            &bundle,
            &presentation,
            &[],
            &[],
            &[(opened.videos[0].clone(), copy.clone())],
        )
        .expect("saves");
        let opened_bundle = load_bundle(&bundle).expect("opens");
        assert_eq!(opened_bundle.data, presentation);
        assert_eq!(opened_bundle.videos, opened.videos);
        assert!(matches!(load_bundle(&path), Err(FileError::NotABundle)));
        assert!(matches!(load_library(&bundle), Err(FileError::NotALibrary)));

        // Cut short: the videos don't fit in the file any more.
        let whole = std::fs::read(&path).expect("reads");
        std::fs::write(&path, &whole[..whole.len() - 10]).expect("writes");
        assert!(matches!(load_library(&path), Err(FileError::Damaged(_))));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The library stored in `tests/fixtures/library-v24.oplib`.
    fn sample_library() -> Library {
        Library {
            categories: vec!["Hymns".into(), "Empty".into()],
            decks: vec![
                model::LibraryDeck {
                    title: "Amazing Grace".into(),
                    category: Some("Hymns".into()),
                    slide_size: SlideSize::WIDESCREEN,
                    slides: model::slides_from_text(AMAZING_GRACE, SlideSize::WIDESCREEN),
                    fade_ms: None,
                    info: model::DeckInfo {
                        author: "John Newton".into(),
                        copyright: String::new(),
                        ccli_number: None,
                    },
                },
                model::LibraryDeck {
                    title: "Welcome".into(),
                    category: None,
                    slide_size: SlideSize::WIDE,
                    slides: vec![styled_slide(SlideSize::WIDE)],
                    fade_ms: Some(0),
                    info: model::DeckInfo::default(),
                },
            ],
        }
    }

    #[test]
    fn libraries_round_trip() {
        let library = sample_library();
        let bytes = encode_library(&library, &[], &[]).expect("encodes");
        assert_eq!(&bytes[..8], b"OPENPLIB");
        assert_eq!(decode_library(&bytes).expect("decodes").0, library);
    }

    #[test]
    fn presentations_and_libraries_are_not_confused() {
        let presentation = encode(&sample(), &[], &[]).expect("encodes");
        let library = encode_library(&sample_library(), &[], &[]).expect("encodes");
        assert!(matches!(
            decode_library(&presentation),
            Err(FileError::NotALibrary)
        ));
        assert!(matches!(decode(&library), Err(FileError::NotAPresentation)));
    }

    /// Library files exported today must import in later versions (once
    /// 1.0 is out).
    #[test]
    fn decks_round_trip_and_are_not_confused_with_other_files() {
        let deck = sample_library().decks[0].clone();
        let bytes = encode_deck(&deck, &[], &[]).expect("encodes");
        assert_eq!(&bytes[..8], b"OPENPDCK");
        assert_eq!(decode_deck(&bytes).expect("decodes").0, deck);
        assert!(matches!(
            decode_deck(&encode_library(&sample_library(), &[], &[]).expect("encodes")),
            Err(FileError::NotADeck)
        ));
        assert!(matches!(
            decode_library(&bytes),
            Err(FileError::NotALibrary)
        ));
        assert!(matches!(decode(&bytes), Err(FileError::NotAPresentation)));
    }

    #[test]
    fn opens_the_version_24_deck_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v24.opd");
        let bytes = std::fs::read(path).expect("fixture is committed");
        assert_eq!(
            decode_deck(&bytes).expect("decodes").0,
            sample_library().decks[0]
        );
    }

    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_24_deck_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v24.opd");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(
            path,
            encode_deck(&sample_library().decks[0], &[], &[]).expect("encodes"),
        )
        .expect("writes");
    }

    #[test]
    fn opens_the_version_24_library_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v24.oplib");
        let bytes = std::fs::read(path).expect("fixture is committed");
        assert_eq!(
            decode_library(&bytes).expect("decodes"),
            (sample_library(), vec![sample_image()], Vec::new())
        );
    }

    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_24_library_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v24.oplib");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(
            path,
            encode_library(&sample_library(), &[sample_image()], &[]).expect("encodes"),
        )
        .expect("writes");
    }

    /// Writes the fixture. Run once by hand when a new format version is
    /// introduced (with a new file name); never overwrite an old fixture.
    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_24_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v24.opp");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(
            path,
            encode(&sample(), &[sample_image()], &[]).expect("encodes"),
        )
        .expect("writes");
    }
}
