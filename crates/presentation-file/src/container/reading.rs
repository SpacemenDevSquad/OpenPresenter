//! Reading the container every file is.

use crate::container::compression::decompress;
use crate::container::format::{
    ENCODING_BROTLI, ENCODING_STORED, FORMAT_VERSION, HEADER_SIZE, KIND_DATA, KIND_FONTS,
    KIND_IMAGES, KIND_SOUNDS, KIND_VIDEO, KIND_VIDEOS, SECTION_ENTRY_SIZE,
};
use crate::error::FileError;
use crate::packed::{Attachments, PackedFont, PackedSound, PackedVideo};
use model::{ImageId, StoredImage};
use serde::de::DeserializeOwned;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// What a container holds.
pub(crate) struct Container<T> {
    pub(crate) value: T,
    pub(crate) attachments: Attachments,
    pub(crate) videos: Vec<PackedVideo>,
    /// Where each video's bytes are in the file (offset, length), in the
    /// order of `videos`.
    pub(crate) video_ranges: Vec<(u64, u64)>,
}

/// Reads the container from ADR-0004 from `reader` (`length` bytes long).
/// Video sections aren't read, only found: copy them with
/// [`LibraryFile::copy_video`](crate::LibraryFile::copy_video). `wrong_file` is returned when the magic
/// doesn't match (a different kind of file).
pub(crate) fn read_container<T: DeserializeOwned>(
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
    // Nothing saved before 1.0 is converted (ADR-0004).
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
    let mut fonts: Option<Vec<PackedFont>> = None;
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
            KIND_FONTS if fonts.is_none() && encoding == ENCODING_STORED => {
                let section = read_at(reader, offset, size)?;
                fonts = Some(
                    postcard::from_bytes(&section)
                        .map_err(|error| damaged(format!("the fonts can't be read ({error})")))?,
                );
            }
            KIND_FONTS => return Err(damaged("an unexpected fonts section".into())),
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
        attachments: Attachments {
            images: images.unwrap_or_default(),
            sounds: sounds.unwrap_or_default(),
            fonts: fonts.unwrap_or_default(),
        },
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

/// Reads the container from bytes in memory: the data, and its pictures,
/// sounds and fonts.
pub(crate) fn decode_container<T: DeserializeOwned>(
    magic: &[u8; 8],
    bytes: &[u8],
    wrong_file: FileError,
) -> Result<(T, Attachments), FileError> {
    let container = read_container(
        &mut std::io::Cursor::new(bytes),
        bytes.len() as u64,
        magic,
        wrong_file,
    )?;
    Ok((container.value, container.attachments))
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>, FileError> {
    std::fs::read(path).map_err(|source| FileError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn read_u16(bytes: &[u8], at: usize) -> u16 {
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
#[path = "../../tests/unit/container/reading.rs"]
mod tests;
