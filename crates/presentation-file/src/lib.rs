//! # OpenPresenter presentation files (`.opp`)
//!
//! Reads and writes OpenPresenter's own file type: one self-contained file
//! per presentation, as small as possible, so it is easy to send to other
//! people. The format is described in ADR-0006:
//!
//! ```text
//! "OPENPRES" | format version u16 | section count u16 | section table | section bytes
//! ```
//!
//! Version 1 has one section: the [`model::Presentation`], encoded with
//! `postcard` and compressed with Brotli at its highest quality. Later
//! versions add sections for images and video, stored as-is.
//!
//! Also imports plain-text slides (a blank line starts a new slide).
//!
//! ## Boundaries
//!
//! - Converts between files and `model` types. No UI, no rendering.
//! - Used by the operator only. The output engine never opens files
//!   (ADR-0005).

use model::{Item, Presentation};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// File extension, without the dot.
pub const EXTENSION: &str = "opp";

/// The format version this build reads and writes.
pub const FORMAT_VERSION: u16 = 1;

/// First bytes of every `.opp` file.
const MAGIC: &[u8; 8] = b"OPENPRES";

/// Size of the fixed header before the section table.
const HEADER_SIZE: usize = 12;

/// Size of one section table entry.
const SECTION_ENTRY_SIZE: usize = 24;

/// Section kind: the presentation data.
const KIND_PRESENTATION: u16 = 1;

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
    /// The file was saved by a newer OpenPresenter.
    #[error(
        "this presentation was saved by a newer OpenPresenter (file format {found}); \
         this version reads format {FORMAT_VERSION}. Please update OpenPresenter"
    )]
    NewerVersion {
        /// The file's format version.
        found: u16,
    },
    /// The file is damaged or incomplete.
    #[error("the presentation file is damaged: {0}")]
    Damaged(String),
    /// The presentation couldn't be encoded.
    #[error("could not encode the presentation: {0}")]
    Encode(String),
}

/// Encodes a presentation as the bytes of a `.opp` file.
pub fn encode(presentation: &Presentation) -> Result<Vec<u8>, FileError> {
    let data =
        postcard::to_stdvec(presentation).map_err(|error| FileError::Encode(error.to_string()))?;
    let compressed = compress(&data).map_err(|error| FileError::Encode(error.to_string()))?;

    let data_offset = (HEADER_SIZE + SECTION_ENTRY_SIZE) as u64;
    let mut bytes = Vec::with_capacity(data_offset as usize + compressed.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&KIND_PRESENTATION.to_le_bytes());
    bytes.extend_from_slice(&ENCODING_BROTLI.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&data_offset.to_le_bytes());
    bytes.extend_from_slice(&(compressed.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&compressed);
    Ok(bytes)
}

/// Reads a presentation from the bytes of a `.opp` file.
pub fn decode(bytes: &[u8]) -> Result<Presentation, FileError> {
    if bytes.len() < HEADER_SIZE || &bytes[..8] != MAGIC {
        return Err(FileError::NotAPresentation);
    }
    let version = read_u16(bytes, 8);
    if version > FORMAT_VERSION {
        return Err(FileError::NewerVersion { found: version });
    }
    if version == 0 {
        return Err(FileError::Damaged("format version 0".into()));
    }
    let section_count = usize::from(read_u16(bytes, 10));
    let table_end = HEADER_SIZE + section_count * SECTION_ENTRY_SIZE;
    if bytes.len() < table_end {
        return Err(FileError::Damaged("the section table is cut off".into()));
    }

    let mut presentation = None;
    for index in 0..section_count {
        let entry = HEADER_SIZE + index * SECTION_ENTRY_SIZE;
        let kind = read_u16(bytes, entry);
        let encoding = read_u16(bytes, entry + 2);
        let reserved = read_u32(bytes, entry + 4);
        let offset = read_u64(bytes, entry + 8);
        let length = read_u64(bytes, entry + 16);
        if reserved != 0 {
            return Err(FileError::Damaged(format!(
                "section {index} has unexpected data"
            )));
        }
        let section = offset
            .checked_add(length)
            .filter(|end| *end <= bytes.len() as u64)
            .map(|end| &bytes[offset as usize..end as usize])
            .ok_or_else(|| FileError::Damaged(format!("section {index} is cut off")))?;
        match kind {
            KIND_PRESENTATION if presentation.is_none() => {
                let data = match encoding {
                    ENCODING_BROTLI => decompress(section)?,
                    ENCODING_STORED => section.to_vec(),
                    other => {
                        return Err(FileError::Damaged(format!(
                            "unknown encoding {other} in section {index}"
                        )));
                    }
                };
                let decoded: Presentation = postcard::from_bytes(&data).map_err(|error| {
                    FileError::Damaged(format!("the presentation data can't be read ({error})"))
                })?;
                presentation = Some(decoded);
            }
            KIND_PRESENTATION => {
                return Err(FileError::Damaged("two presentation sections".into()));
            }
            other => {
                return Err(FileError::Damaged(format!("unknown section kind {other}")));
            }
        }
    }
    presentation.ok_or_else(|| FileError::Damaged("no presentation section".into()))
}

/// Saves a presentation. Writes a temporary file next to `path` and renames
/// it over the old one, so a crash never leaves half a file.
pub fn save(path: &Path, presentation: &Presentation) -> Result<(), FileError> {
    let bytes = encode(presentation)?;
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

/// Opens a presentation file.
pub fn load(path: &Path) -> Result<Presentation, FileError> {
    let bytes = std::fs::read(path).map_err(|source| FileError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    decode(&bytes)
}

/// Makes an item from plain text: a blank line starts a new slide.
pub fn item_from_text(title: impl Into<String>, text: &str) -> Item {
    Item {
        title: title.into(),
        slides: model::slides_from_text(text),
    }
}

/// Reads a plain-text file as a new item, titled after the file name.
pub fn import_text(path: &Path) -> Result<Item, FileError> {
    let text = std::fs::read_to_string(path).map_err(|source| FileError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let title = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Imported slides".to_string());
    Ok(item_from_text(title, &text))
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
    use model::Slide;

    const AMAZING_GRACE: &str = include_str!("../../../docs/samples/amazing-grace.txt");

    /// The presentation stored in `tests/fixtures/amazing-grace-v1.opp`.
    fn sample() -> Presentation {
        Presentation {
            items: vec![
                Item {
                    title: "Welcome".into(),
                    slides: vec![Slide::new("Welcome!\nPlease find a seat")],
                },
                item_from_text("amazing-grace", AMAZING_GRACE),
            ],
        }
    }

    #[test]
    fn round_trips() {
        let presentation = sample();
        let bytes = encode(&presentation).expect("encodes");
        assert_eq!(decode(&bytes).expect("decodes"), presentation);
        assert_eq!(
            decode(&encode(&Presentation::default()).expect("encodes")).expect("decodes"),
            Presentation::default()
        );
    }

    #[test]
    fn header_matches_adr_0006() {
        let bytes = encode(&sample()).expect("encodes");
        assert_eq!(&bytes[..8], b"OPENPRES");
        assert_eq!(read_u16(&bytes, 8), 1, "format version");
        assert_eq!(read_u16(&bytes, 10), 1, "one section");
        assert_eq!(read_u16(&bytes, 12), KIND_PRESENTATION);
        assert_eq!(read_u16(&bytes, 14), ENCODING_BROTLI);
        assert_eq!(read_u64(&bytes, 20), 36, "data starts after header + table");
        assert_eq!(read_u64(&bytes, 28) as usize, bytes.len() - 36);
    }

    #[test]
    fn compression_makes_text_much_smaller() {
        let presentation = Presentation {
            items: vec![item_from_text("x", &AMAZING_GRACE.repeat(20))],
        };
        let raw = postcard::to_stdvec(&presentation).expect("encodes").len();
        let file = encode(&presentation).expect("encodes").len();
        assert!(file * 10 < raw, "file {file} bytes vs raw {raw} bytes");
    }

    /// Files saved today must open in every later version. The fixture was
    /// written by format version 1 and is never regenerated.
    #[test]
    fn opens_the_version_1_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v1.opp");
        let bytes = std::fs::read(path).expect("fixture is committed");
        assert_eq!(decode(&bytes).expect("decodes"), sample());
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
        let mut bytes = encode(&sample()).expect("encodes");
        bytes[8..10].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(
            decode(&bytes),
            Err(FileError::NewerVersion { found: 2 })
        ));
    }

    #[test]
    fn rejects_damaged_files() {
        let good = encode(&sample()).expect("encodes");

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
        save(&path, &sample()).expect("saves");
        assert_eq!(load(&path).expect("loads"), sample());
        assert!(!folder.join("service.opp.saving").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn imports_text_titled_after_the_file() {
        let folder = std::env::temp_dir().join(format!("opp-import-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        let path = folder.join("How Great Thou Art.txt");
        std::fs::write(&path, "O Lord my God\n\nThen sings my soul").expect("writes");
        let item = import_text(&path).expect("imports");
        assert_eq!(item.title, "How Great Thou Art");
        assert_eq!(item.slides.len(), 2);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Writes the fixture. Run once by hand when a new format version is
    /// introduced (with a new file name); never overwrite an old fixture.
    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_1_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v1.opp");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(path, encode(&sample()).expect("encodes")).expect("writes");
    }
}
