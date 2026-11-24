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
//! magic, `OPENPLIB`, and a [`model::Library`] as the data.
//!
//! Deck files (`.opd`, ADR-0020) hold one library deck to share: magic
//! `OPENPDCK`, a [`model::LibraryDeck`] as the data.
//!
//! Also imports plain-text slides (a blank line starts a new slide).
//!
//! ## Boundaries
//!
//! - Converts between files and `model` types. No UI, no rendering.
//! - Used by the operator only. The output engine never opens files
//!   (ADR-0005).

use model::{Item, Library, LibraryDeck, Presentation, SlideSize};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// File extension, without the dot.
pub const EXTENSION: &str = "opp";

/// The format version this build reads and writes, for both `.opp` and
/// `.oplib` files.
pub const FORMAT_VERSION: u16 = 5;

/// File extension of library files, without the dot.
pub const LIBRARY_EXTENSION: &str = "oplib";

/// File extension of deck files (one library deck, ADR-0020), without the
/// dot.
pub const DECK_EXTENSION: &str = "opd";

/// First bytes of every `.opp` file.
const MAGIC: &[u8; 8] = b"OPENPRES";

/// First bytes of every `.oplib` file (ADR-0008).
const LIBRARY_MAGIC: &[u8; 8] = b"OPENPLIB";

/// First bytes of every `.opd` file (ADR-0020).
const DECK_MAGIC: &[u8; 8] = b"OPENPDCK";

/// Size of the fixed header before the section table.
const HEADER_SIZE: usize = 12;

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

/// Encodes a presentation as the bytes of a `.opp` file.
pub fn encode(presentation: &Presentation) -> Result<Vec<u8>, FileError> {
    encode_container(MAGIC, presentation)
}

/// Reads a presentation from the bytes of a `.opp` file.
pub fn decode(bytes: &[u8]) -> Result<Presentation, FileError> {
    decode_container(MAGIC, bytes, FileError::NotAPresentation)
}

/// Saves a presentation. Writes a temporary file next to `path` and renames
/// it over the old one, so a crash never leaves half a file.
pub fn save(path: &Path, presentation: &Presentation) -> Result<(), FileError> {
    write_atomically(path, &encode(presentation)?)
}

/// Opens a presentation file.
pub fn load(path: &Path) -> Result<Presentation, FileError> {
    decode(&read_file(path)?)
}

/// Encodes a whole library as the bytes of a `.oplib` file (ADR-0008).
pub fn encode_library(library: &Library) -> Result<Vec<u8>, FileError> {
    encode_container(LIBRARY_MAGIC, library)
}

/// Reads a library from the bytes of a `.oplib` file.
pub fn decode_library(bytes: &[u8]) -> Result<Library, FileError> {
    decode_container(LIBRARY_MAGIC, bytes, FileError::NotALibrary)
}

/// Exports a library to a `.oplib` file, atomically like [`save`].
pub fn save_library(path: &Path, library: &Library) -> Result<(), FileError> {
    write_atomically(path, &encode_library(library)?)
}

/// Opens a `.oplib` library file.
pub fn load_library(path: &Path) -> Result<Library, FileError> {
    decode_library(&read_file(path)?)
}

/// Encodes one library deck as the bytes of a `.opd` file (ADR-0020): its
/// title, category, slide size, fade, song details and slides.
pub fn encode_deck(deck: &LibraryDeck) -> Result<Vec<u8>, FileError> {
    encode_container(DECK_MAGIC, deck)
}

/// Reads a deck from the bytes of a `.opd` file.
pub fn decode_deck(bytes: &[u8]) -> Result<LibraryDeck, FileError> {
    decode_container(DECK_MAGIC, bytes, FileError::NotADeck)
}

/// Exports a deck to a `.opd` file, atomically like [`save`].
pub fn save_deck(path: &Path, deck: &LibraryDeck) -> Result<(), FileError> {
    write_atomically(path, &encode_deck(deck)?)
}

/// Opens a `.opd` deck file.
pub fn load_deck(path: &Path) -> Result<LibraryDeck, FileError> {
    decode_deck(&read_file(path)?)
}

/// Writes the container from ADR-0006: header, one data section (postcard,
/// then Brotli).
fn encode_container<T: Serialize>(magic: &[u8; 8], value: &T) -> Result<Vec<u8>, FileError> {
    let data = postcard::to_stdvec(value).map_err(|error| FileError::Encode(error.to_string()))?;
    let compressed = compress(&data).map_err(|error| FileError::Encode(error.to_string()))?;

    let data_offset = (HEADER_SIZE + SECTION_ENTRY_SIZE) as u64;
    let mut bytes = Vec::with_capacity(data_offset as usize + compressed.len());
    bytes.extend_from_slice(magic);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&KIND_DATA.to_le_bytes());
    bytes.extend_from_slice(&ENCODING_BROTLI.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&data_offset.to_le_bytes());
    bytes.extend_from_slice(&(compressed.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&compressed);
    Ok(bytes)
}

/// Reads the container from ADR-0006. `wrong_file` is returned when the
/// magic doesn't match (a different kind of file).
fn decode_container<T: DeserializeOwned>(
    magic: &[u8; 8],
    bytes: &[u8],
    wrong_file: FileError,
) -> Result<T, FileError> {
    if bytes.len() < HEADER_SIZE || &bytes[..8] != magic {
        return Err(wrong_file);
    }
    let version = read_u16(bytes, 8);
    if version > FORMAT_VERSION {
        return Err(FileError::NewerVersion { found: version });
    }
    if version == 0 {
        return Err(FileError::Damaged("format version 0".into()));
    }
    if version < FORMAT_VERSION {
        return Err(FileError::OlderVersion { found: version });
    }
    let section_count = usize::from(read_u16(bytes, 10));
    let table_end = HEADER_SIZE + section_count * SECTION_ENTRY_SIZE;
    if bytes.len() < table_end {
        return Err(FileError::Damaged("the section table is cut off".into()));
    }

    let mut value = None;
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
            KIND_DATA if value.is_none() => {
                let data = match encoding {
                    ENCODING_BROTLI => decompress(section)?,
                    ENCODING_STORED => section.to_vec(),
                    other => {
                        return Err(FileError::Damaged(format!(
                            "unknown encoding {other} in section {index}"
                        )));
                    }
                };
                let decoded: T = postcard::from_bytes(&data).map_err(|error| {
                    FileError::Damaged(format!("the data can't be read ({error})"))
                })?;
                value = Some(decoded);
            }
            KIND_DATA => {
                return Err(FileError::Damaged("two data sections".into()));
            }
            other => {
                return Err(FileError::Damaged(format!("unknown section kind {other}")));
            }
        }
    }
    value.ok_or_else(|| FileError::Damaged("no data section".into()))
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

/// Reads a plain-text file as a new item with slides of `size`, titled after
/// the file name.
pub fn import_text(path: &Path, size: SlideSize) -> Result<Item, FileError> {
    let text = std::fs::read_to_string(path).map_err(|source| FileError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let title = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Imported slides".to_string());
    Ok(item_from_text(title, &text, size))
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

    /// A slide using every text box setting.
    /// A slide using every element and setting.
    fn styled_slide(size: SlideSize) -> Slide {
        let mut slide = Slide::default();
        slide.elements.push(Element::Rectangle(Rectangle {
            frame: Frame {
                x: 0,
                y: 860,
                width: 700,
                height: 180,
            },
            fill: Color::rgba(0x3B, 0x6B, 0xFF, 0x80),
            stroke_width: 6,
            stroke_style: StrokeStyle::Dashed,
            stroke_color: Color::WHITE,
            corner_radius: 24,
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
            },
            text: "Church name\nest. 1890".into(),
            style: model::TextStyle {
                font_family: "Montserrat".into(),
                font_size: 48,
                autosize: true,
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
        }));
        slide.label = Some(model::SlideLabel {
            name: "Welcome".into(),
            color: Color::rgb(0x2E, 0xA0, 0x43),
        });
        slide.disabled = true;
        slide
    }

    /// The presentation stored in `tests/fixtures/amazing-grace-v5.opp`.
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
        assert_eq!(read_u16(&bytes, 8), 5, "format version");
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
        let file = encode(&presentation).expect("encodes").len();
        assert!(file * 10 < raw, "file {file} bytes vs raw {raw} bytes");
    }

    /// Files saved today must open in later versions (once 1.0 is out).
    /// The fixture was written by format version 5 and is never regenerated.
    #[test]
    fn opens_the_version_5_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v5.opp");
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
        bytes[8..10].copy_from_slice(&6u16.to_le_bytes());
        assert!(matches!(
            decode(&bytes),
            Err(FileError::NewerVersion { found: 6 })
        ));
    }

    #[test]
    fn rejects_older_versions() {
        let mut bytes = encode(&sample()).expect("encodes");
        bytes[8..10].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(
            decode(&bytes),
            Err(FileError::OlderVersion { found: 2 })
        ));
        let mut library = encode_library(&sample_library()).expect("encodes");
        library[8..10].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(
            decode_library(&library),
            Err(FileError::OlderVersion { found: 2 })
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
        let item = import_text(&path, SlideSize::STANDARD).expect("imports");
        assert_eq!(item.title, "How Great Thou Art");
        assert_eq!(item.slides.len(), 2);
        assert_eq!(item.slides[1].text(), "Then sings my soul");
        assert_eq!(item.slides[1].elements[0].frame().width, 1296);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The library stored in `tests/fixtures/library-v5.oplib`.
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
        let bytes = encode_library(&library).expect("encodes");
        assert_eq!(&bytes[..8], b"OPENPLIB");
        assert_eq!(decode_library(&bytes).expect("decodes"), library);
    }

    #[test]
    fn presentations_and_libraries_are_not_confused() {
        let presentation = encode(&sample()).expect("encodes");
        let library = encode_library(&sample_library()).expect("encodes");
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
        let bytes = encode_deck(&deck).expect("encodes");
        assert_eq!(&bytes[..8], b"OPENPDCK");
        assert_eq!(decode_deck(&bytes).expect("decodes"), deck);
        assert!(matches!(
            decode_deck(&encode_library(&sample_library()).expect("encodes")),
            Err(FileError::NotADeck)
        ));
        assert!(matches!(
            decode_library(&bytes),
            Err(FileError::NotALibrary)
        ));
        assert!(matches!(decode(&bytes), Err(FileError::NotAPresentation)));
    }

    #[test]
    fn opens_the_version_5_deck_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v5.opd");
        let bytes = std::fs::read(path).expect("fixture is committed");
        assert_eq!(
            decode_deck(&bytes).expect("decodes"),
            sample_library().decks[0]
        );
    }

    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_5_deck_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v5.opd");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(
            path,
            encode_deck(&sample_library().decks[0]).expect("encodes"),
        )
        .expect("writes");
    }

    #[test]
    fn opens_the_version_5_library_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v5.oplib");
        let bytes = std::fs::read(path).expect("fixture is committed");
        assert_eq!(decode_library(&bytes).expect("decodes"), sample_library());
    }

    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_5_library_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v5.oplib");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(path, encode_library(&sample_library()).expect("encodes")).expect("writes");
    }

    /// Writes the fixture. Run once by hand when a new format version is
    /// introduced (with a new file name); never overwrite an old fixture.
    #[test]
    #[ignore = "writes tests/fixtures; run by hand for a new format version"]
    fn write_version_5_fixture() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v5.opp");
        assert!(!path.exists(), "fixtures must never be overwritten");
        std::fs::write(path, encode(&sample()).expect("encodes")).expect("writes");
    }
}
