use crate::error::FileError;
use crate::libraries::{decode_library, encode_library};
use crate::presentations::{decode, encode};
use crate::test_support::{sample, sample_image, sample_library};
use std::path::Path;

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

#[test]
fn opens_the_version_1_library_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v1.oplib");
    let bytes = std::fs::read(path).expect("fixture is committed");
    assert_eq!(
        decode_library(&bytes).expect("decodes"),
        (sample_library(), vec![sample_image()], Vec::new())
    );
}

#[test]
#[ignore = "writes tests/fixtures; run by hand for a new format version"]
fn write_version_1_library_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v1.oplib");
    assert!(!path.exists(), "fixtures must never be overwritten");
    std::fs::write(
        path,
        encode_library(&sample_library(), &[sample_image()], &[]).expect("encodes"),
    )
    .expect("writes");
}
