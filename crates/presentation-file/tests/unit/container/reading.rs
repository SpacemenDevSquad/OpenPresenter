use crate::container::format::{ENCODING_BROTLI, FORMAT_VERSION, KIND_DATA};
use crate::container::reading::{read_u16, read_u64};
use crate::error::FileError;
use crate::packed::Attachments;
use crate::presentations::{decode, encode};
use crate::test_support::sample;

#[test]
fn header_matches_adr_0006() {
    let bytes = encode(&sample(), &Attachments::default()).expect("encodes");
    assert_eq!(&bytes[..8], b"OPENPRES");
    assert_eq!(read_u16(&bytes, 8), FORMAT_VERSION, "format version");
    assert_eq!(read_u16(&bytes, 10), 1, "one section");
    assert_eq!(read_u16(&bytes, 12), KIND_DATA);
    assert_eq!(read_u16(&bytes, 14), ENCODING_BROTLI);
    assert_eq!(read_u64(&bytes, 20), 36, "data starts after header + table");
    assert_eq!(read_u64(&bytes, 28) as usize, bytes.len() - 36);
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
    let mut bytes = encode(&sample(), &Attachments::default()).expect("encodes");
    let newer = FORMAT_VERSION + 1;
    bytes[8..10].copy_from_slice(&newer.to_le_bytes());
    assert!(matches!(
        decode(&bytes),
        Err(FileError::NewerVersion { found }) if found == newer
    ));
}

#[test]
fn refuses_files_from_before_this_format() {
    let mut bytes = encode(&sample(), &Attachments::default()).expect("encodes");
    bytes[8..10].copy_from_slice(&1u16.to_le_bytes());
    assert!(matches!(
        decode(&bytes),
        Err(FileError::OlderVersion { found: 1 })
    ));
}

#[test]
fn version_0_is_damaged() {
    let mut bytes = encode(&sample(), &Attachments::default()).expect("encodes");
    bytes[8..10].copy_from_slice(&0u16.to_le_bytes());
    assert!(matches!(decode(&bytes), Err(FileError::Damaged(_))));
}

#[test]
fn rejects_damaged_files() {
    let good = encode(&sample(), &Attachments::default()).expect("encodes");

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
