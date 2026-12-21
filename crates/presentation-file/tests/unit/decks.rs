use crate::decks::{decode_deck, encode_deck};
use crate::error::FileError;
use crate::libraries::{decode_library, encode_library};
use crate::packed::Attachments;
use crate::presentations::decode;
use crate::test_support::sample_library;
use std::path::Path;

/// Library files exported by 1.0 must import in every later version.
#[test]
fn decks_round_trip_and_are_not_confused_with_other_files() {
    let deck = sample_library().decks[0].clone();
    let bytes = encode_deck(&deck, &Attachments::default()).expect("encodes");
    assert_eq!(&bytes[..8], b"OPENPDCK");
    assert_eq!(decode_deck(&bytes).expect("decodes").0, deck);
    assert!(matches!(
        decode_deck(&encode_library(&sample_library(), &Attachments::default()).expect("encodes")),
        Err(FileError::NotADeck)
    ));
    assert!(matches!(
        decode_library(&bytes),
        Err(FileError::NotALibrary)
    ));
    assert!(matches!(decode(&bytes), Err(FileError::NotAPresentation)));
}

#[test]
fn opens_the_version_1_deck_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v1.opd");
    let bytes = std::fs::read(path).expect("fixture is committed");
    assert_eq!(
        decode_deck(&bytes).expect("decodes").0,
        sample_library().decks[0]
    );
}

#[test]
#[ignore = "writes tests/fixtures; run by hand for a new format version"]
fn write_version_1_deck_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v1.opd");
    assert!(!path.exists(), "fixtures must never be overwritten");
    std::fs::write(
        path,
        encode_deck(&sample_library().decks[0], &Attachments::default()).expect("encodes"),
    )
    .expect("writes");
}
