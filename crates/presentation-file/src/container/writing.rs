//! Writing the container every file is.

use crate::container::compression::compress;
use crate::container::format::{
    ENCODING_BROTLI, ENCODING_STORED, FORMAT_VERSION, HEADER_SIZE, KIND_DATA, KIND_FONTS,
    KIND_IMAGES, KIND_SOUNDS, KIND_VIDEOS, SECTION_ENTRY_SIZE,
};
use crate::error::FileError;
use crate::packed::{Attachments, PackedVideo};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A section to write: its kind, encoding and bytes.
type Section = (u16, u16, Vec<u8>);

/// The sections every container has: the data (postcard, then Brotli), the
/// pictures, sounds and fonts if any (stored: they are compressed already,
/// ADR-0009), and the list of videos if any (ADR-0004).
pub(crate) fn memory_sections<T: Serialize>(
    value: &T,
    attachments: &Attachments,
    videos: &[PackedVideo],
) -> Result<Vec<Section>, FileError> {
    let Attachments {
        images,
        sounds,
        fonts,
    } = attachments;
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
    if !fonts.is_empty() {
        let fonts = postcard::to_stdvec(fonts).map_err(|error| encode_error(&error))?;
        sections.push((KIND_FONTS, ENCODING_STORED, fonts));
    }
    if !videos.is_empty() {
        let videos = postcard::to_stdvec(videos).map_err(|error| encode_error(&error))?;
        sections.push((KIND_VIDEOS, ENCODING_STORED, videos));
    }
    Ok(sections)
}

/// The header and section table for sections of these kinds, encodings
/// and lengths, laid out one after another after the table.
pub(crate) fn container_header(magic: &[u8; 8], entries: &[(u16, u16, u64)]) -> Vec<u8> {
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

/// Writes the container from ADR-0004 into memory: header, data section,
/// pictures, sounds and fonts.
pub(crate) fn encode_container<T: Serialize>(
    magic: &[u8; 8],
    value: &T,
    attachments: &Attachments,
) -> Result<Vec<u8>, FileError> {
    let sections = memory_sections(value, attachments, &[])?;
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

/// Writes a temporary file next to `path` and renames it over the old one,
/// so a crash never leaves half a file.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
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
