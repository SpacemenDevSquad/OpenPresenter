use crate::container::reading::read_u16;
use crate::decks::{decode_deck, encode_deck};
use crate::error::FileError;
use crate::libraries::{decode_library, encode_library};
use crate::packed::Attachments;
use crate::packed::PackedSound;
use crate::plain_text::item_from_text;
use crate::presentations::{decode, encode, load, save};
use crate::test_support::{
    AMAZING_GRACE, fixture_attachments, sample, sample_image, sample_library, with_images,
};
use model::{Presentation, SlideSize, StoredMedia};
use std::path::Path;

#[test]
fn round_trips() {
    let presentation = sample();
    let bytes = encode(&presentation, &Attachments::default()).expect("encodes");
    assert_eq!(decode(&bytes).expect("decodes").0, presentation);
    assert_eq!(
        decode(&encode(&Presentation::default(), &Attachments::default()).expect("encodes"))
            .expect("decodes"),
        (Presentation::default(), Attachments::default())
    );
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
    let file = encode(&presentation, &Attachments::default())
        .expect("encodes")
        .len();
    assert!(file * 10 < raw, "file {file} bytes vs raw {raw} bytes");
}

/// Files saved by 1.0 must open in every later version. The fixture was
/// written by format version 4 and is never regenerated.
#[test]
fn opens_the_version_4_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v4.opp");
    let bytes = std::fs::read(path).expect("fixture is committed");
    assert_eq!(
        decode(&bytes).expect("decodes"),
        (sample(), fixture_attachments())
    );
}

#[test]
fn pictures_travel_with_the_file() {
    let images = vec![sample_image()];
    let bytes = encode(&sample(), &with_images(images.clone())).expect("encodes");
    assert_eq!(read_u16(&bytes, 10), 2, "a data and a pictures section");
    assert_eq!(
        decode(&bytes).expect("decodes"),
        (sample(), with_images(images))
    );
}

#[test]
fn a_damaged_picture_is_reported() {
    let mut image = sample_image();
    image.bytes.push(b'!');
    let bytes = encode(&sample(), &with_images(vec![image])).expect("encodes");
    assert!(matches!(decode(&bytes), Err(FileError::Damaged(_))));
}

#[test]
fn save_and_load_through_a_file() {
    let folder = std::env::temp_dir().join(format!("opp-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join("service.opp");
    save(&path, &sample(), &Attachments::default()).expect("saves");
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
    let attachments = Attachments {
        sounds: sounds.clone(),
        ..Attachments::default()
    };
    let bytes = encode(&sample(), &attachments).expect("encodes");
    assert_eq!(
        decode(&bytes).expect("decodes"),
        (sample(), attachments.clone())
    );
    let deck = encode_deck(&sample_library().decks[0], &attachments).expect("encodes");
    assert_eq!(decode_deck(&deck).expect("decodes").1.sounds, sounds);
    let library = encode_library(&sample_library(), &attachments).expect("encodes");
    assert_eq!(decode_library(&library).expect("decodes").1.sounds, sounds);
}

/// Writes the fixture. Run once by hand when a new format version is
/// introduced (with a new file name); never overwrite an old fixture.
#[test]
#[ignore = "writes tests/fixtures; run by hand for a new format version"]
fn write_version_4_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/amazing-grace-v4.opp");
    assert!(!path.exists(), "fixtures must never be overwritten");
    std::fs::write(
        path,
        encode(&sample(), &fixture_attachments()).expect("encodes"),
    )
    .expect("writes");
}

#[test]
fn fonts_travel_with_the_file() {
    let attachments = Attachments {
        fonts: vec![crate::test_support::sample_font()],
        ..Attachments::default()
    };
    let bytes = encode(&sample(), &attachments).expect("encodes");
    assert_eq!(read_u16(&bytes, 10), 2, "a data and a fonts section");
    assert_eq!(decode(&bytes).expect("decodes"), (sample(), attachments));
}
