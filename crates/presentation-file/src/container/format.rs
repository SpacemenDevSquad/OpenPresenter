//! The numbers the format is made of (ADR-0006).

/// The format version this build reads and writes, for both `.opp` and
/// `.oplib` files.
pub const FORMAT_VERSION: u16 = 3;

/// Size of the fixed header before the section table.
pub(crate) const HEADER_SIZE: usize = 12;

/// Section kind: the pictures the data uses (ADR-0009).
pub(crate) const KIND_IMAGES: u16 = 2;

/// Section kind: the list of videos packed in the file (ADR-0004), in the
/// order of their [`KIND_VIDEO`] sections.
pub(crate) const KIND_VIDEOS: u16 = 3;

/// Section kind: one video file's bytes, stored as they are (H.264 is
/// compressed already).
pub(crate) const KIND_VIDEO: u16 = 4;

/// Section kind: the sounds the data uses (ADR-0012), with their bytes,
/// stored as they are (AAC is compressed already). Sounds travel inside
/// files like pictures; videos only in bundles and libraries.
pub(crate) const KIND_SOUNDS: u16 = 5;

/// Section kind: the font files the data uses that aren't bundled
/// (ADR-0002), each with its name and bytes, stored as they are (fonts
/// are mostly compressed already, and small beside pictures).
pub(crate) const KIND_FONTS: u16 = 6;

/// Size of one section table entry.
pub(crate) const SECTION_ENTRY_SIZE: usize = 24;

/// Section kind: the file's data (the presentation, or the library).
pub(crate) const KIND_DATA: u16 = 1;

/// Section encoding: stored as-is.
pub(crate) const ENCODING_STORED: u16 = 0;

/// Section encoding: Brotli-compressed.
pub(crate) const ENCODING_BROTLI: u16 = 1;

/// Brotli quality: 11 is the highest (smallest file, slowest to save).
pub(crate) const BROTLI_QUALITY: u32 = 11;

/// Brotli window: 2^24 bytes = 16 MB, the largest standard window.
pub(crate) const BROTLI_WINDOW_BITS: u32 = 24;

/// Largest presentation section accepted after decompression. Text-only
/// presentations are kilobytes; this only stops a damaged or malicious file
/// from expanding until memory runs out.
pub(crate) const MAX_PRESENTATION_BYTES: u64 = 256 * 1024 * 1024;
