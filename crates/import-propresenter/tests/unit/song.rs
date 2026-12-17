use crate::error::ImportError;
use crate::proto;
use crate::song::{find_songs, read_song};
use crate::test_support::{amazing_grace, labels, temporary_folder, texts};
use model::{Color, DeckInfo, SlideSize};
use prost::Message;

const SIZE: SlideSize = SlideSize::WIDESCREEN;

#[test]
fn a_song_follows_its_chosen_arrangement() {
    let bytes = amazing_grace().encode_to_vec();
    let song = read_song(&bytes, "file", None).expect("reads");
    assert_eq!(song.item.title, "Amazing Grace");
    assert_eq!(
        labels(&song.item),
        ["Verse 1", "Verse 1", "Chorus", "Verse 2", "Chorus"]
    );
    assert_eq!(
        texts(&song.item)[0],
        "Amazing grace! How sweet the sound\nThat saved a wretch like me!"
    );
    assert_eq!(song.item.slide_size, SIZE);
    assert!(song.problems.is_empty());
    let chorus = song.item.slides[2].label.as_ref().expect("labeled");
    assert_eq!(chorus.color, Color::rgba(255, 0, 0, 255));
}

#[test]
fn without_an_arrangement_each_group_comes_once_in_order() {
    let mut presentation = amazing_grace();
    presentation.arrangements.clear();
    presentation.selected_arrangement = None;
    let song = read_song(&presentation.encode_to_vec(), "file", None).expect("reads");
    assert_eq!(
        labels(&song.item),
        ["Verse 1", "Verse 1", "Chorus", "Verse 2"]
    );

    // No groups at all: the slides in the order they're stored.
    presentation.cue_groups.clear();
    let song = read_song(&presentation.encode_to_vec(), "file", None).expect("reads");
    assert_eq!(song.item.slides.len(), 4);
    assert_eq!(labels(&song.item), ["", "", "", ""]);
}

#[test]
fn song_details_are_kept() {
    let song = read_song(&amazing_grace().encode_to_vec(), "file", None).expect("reads");
    assert_eq!(
        song.item.info,
        DeckInfo {
            author: "John Newton".into(),
            copyright: "1779 Public Domain".into(),
            ccli_number: Some(22025),
        }
    );
}

#[test]
fn media_is_reported_and_its_slide_kept_blank() {
    let mut presentation = amazing_grace();
    presentation.cues[2].actions = vec![proto::Action {
        media: Some(proto::Empty {}),
        slide: None,
    }];
    let song = read_song(&presentation.encode_to_vec(), "file", None).expect("reads");
    assert_eq!(texts(&song.item)[2], "");
    assert_eq!(song.problems.len(), 1);
    assert!(song.problems[0].contains("2 slides had pictures, video or audio"));
}

#[test]
fn other_files_are_not_songs() {
    assert!(matches!(
        read_song(b"Amazing grace, how sweet the sound", "notes", None),
        Err(ImportError::NotASong(name)) if name == "notes"
    ));
    assert!(read_song(b"", "empty", None).is_err());
}

#[test]
fn a_song_without_a_name_is_named_after_its_file() {
    let mut presentation = amazing_grace();
    presentation.name.clear();
    let song = read_song(
        &presentation.encode_to_vec(),
        "Amazing Grace (Chris Tomlin)",
        None,
    )
    .expect("reads");
    assert_eq!(song.item.title, "Amazing Grace (Chris Tomlin)");
}

#[test]
fn finds_songs_in_a_library_folder() {
    let folder = temporary_folder("library");
    std::fs::create_dir_all(folder.join("Hymns")).expect("creates");
    std::fs::create_dir_all(folder.join(".hidden")).expect("creates");
    for file in [
        "B.pro",
        "Hymns/A.PRO",
        ".hidden/C.pro",
        "notes.txt",
        ".D.pro",
    ] {
        std::fs::write(folder.join(file), b"").expect("writes");
    }
    let found: Vec<String> = find_songs(&folder)
        .iter()
        .map(|path| {
            path.strip_prefix(&folder)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert_eq!(found, ["B.pro", "Hymns/A.PRO"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_year_isnt_repeated_when_the_publisher_line_has_it() {
    // Real ProPresenter files store the year both on its own and at the
    // start of the publisher line.
    let mut presentation = amazing_grace();
    let ccli = presentation.ccli.as_mut().expect("has CCLI details");
    ccli.copyright_year = 2022;
    ccli.publisher = "2022 Sunday Morning Songs".into();
    let song = read_song(&presentation.encode_to_vec(), "file", None).expect("reads");
    assert_eq!(song.item.info.copyright, "2022 Sunday Morning Songs");
}

#[test]
fn disabled_slides_stay_disabled() {
    let mut presentation = amazing_grace();
    presentation.cues[1].is_enabled = false;
    let song = read_song(&presentation.encode_to_vec(), "file", None).expect("reads");
    let disabled: Vec<bool> = song
        .item
        .slides
        .iter()
        .map(|slide| slide.disabled)
        .collect();
    // Cue "b" is the second slide of Verse 1.
    assert_eq!(disabled, [false, true, false, false, false]);

    // Software that never writes the flag: everything is enabled.
    for cue in &mut presentation.cues {
        cue.is_enabled = false;
    }
    let song = read_song(&presentation.encode_to_vec(), "file", None).expect("reads");
    assert!(song.item.slides.iter().all(|slide| !slide.disabled));
}
