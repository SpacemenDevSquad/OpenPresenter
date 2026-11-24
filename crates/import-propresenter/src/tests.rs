//! Without real ProPresenter files yet (the owner provides them later), the
//! tests build ProPresenter messages in code, encode them as ProPresenter
//! would, and import them.

use super::*;
use model::Slide;
use std::io::Write;

const SIZE: SlideSize = SlideSize::WIDESCREEN;

fn uuid(id: &str) -> Option<proto::Uuid> {
    Some(proto::Uuid { string: id.into() })
}

fn rtf(text: &str) -> Vec<u8> {
    let body = text.replace('\n', "\\\n");
    format!(
        "{{\\rtf1\\ansi\\ansicpg1252\\cocoartf2580{{\\fonttbl\\f0\\fswiss Helvetica;}}\\f0\\fs120 {body}}}"
    )
    .into_bytes()
}

fn text_action(text: &str) -> proto::Action {
    proto::Action {
        media: None,
        slide: Some(proto::SlideType {
            presentation: Some(proto::PresentationSlide {
                base_slide: Some(proto::Slide {
                    elements: vec![proto::SlideElement {
                        element: Some(proto::GraphicsElement {
                            name: "Lyrics".into(),
                            text: Some(proto::Text {
                                rtf_data: rtf(text),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                    }],
                    ..Default::default()
                }),
            }),
        }),
    }
}

fn cue(id: &str, text: &str) -> proto::Cue {
    proto::Cue {
        uuid: uuid(id),
        name: String::new(),
        actions: vec![text_action(text)],
        is_enabled: true,
    }
}

fn group(id: &str, name: &str, cues: &[&str], color: (f32, f32, f32)) -> proto::CueGroup {
    proto::CueGroup {
        group: Some(proto::Group {
            uuid: uuid(id),
            name: name.into(),
            color: Some(proto::Color {
                red: color.0,
                green: color.1,
                blue: color.2,
                alpha: 1.0,
            }),
        }),
        cue_identifiers: cues
            .iter()
            .map(|cue| proto::Uuid {
                string: (*cue).into(),
            })
            .collect(),
    }
}

fn arrangement(id: &str, groups: &[&str]) -> proto::Arrangement {
    proto::Arrangement {
        uuid: uuid(id),
        name: id.into(),
        group_identifiers: groups
            .iter()
            .map(|group| proto::Uuid {
                string: (*group).into(),
            })
            .collect(),
    }
}

/// "Amazing Grace": verse 1 (two slides), chorus (one), verse 2 (one); the
/// arrangement "sung" is V1 C V2 C.
fn amazing_grace() -> proto::Presentation {
    proto::Presentation {
        name: "Amazing Grace".into(),
        selected_arrangement: uuid("sung"),
        arrangements: vec![
            arrangement("plain", &["v1", "v2"]),
            arrangement("sung", &["v1", "c", "v2", "c"]),
        ],
        cue_groups: vec![
            group("v1", "Verse 1", &["a", "b"], (0.0, 0.5, 0.0)),
            group("c", "Chorus", &["c1"], (1.0, 0.0, 0.0)),
            group("v2", "Verse 2", &["d"], (0.0, 0.0, 1.0)),
        ],
        cues: vec![
            cue(
                "a",
                "Amazing grace! How sweet the sound\nThat saved a wretch like me!",
            ),
            cue(
                "b",
                "I once was lost, but now am found;\nWas blind, but now I see.",
            ),
            cue("c1", "Chorus line"),
            cue("d", "'Twas grace that taught my heart to fear"),
        ],
        ccli: Some(proto::Ccli {
            author: "John Newton".into(),
            artist_credits: String::new(),
            publisher: "Public Domain".into(),
            copyright_year: 1779,
            song_number: 22025,
        }),
    }
}

fn texts(item: &Item) -> Vec<String> {
    item.slides.iter().map(Slide::text).collect()
}

fn labels(item: &Item) -> Vec<String> {
    item.slides
        .iter()
        .map(|slide| {
            slide
                .label
                .as_ref()
                .map(|label| label.name.clone())
                .unwrap_or_default()
        })
        .collect()
}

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
fn a_playlist_entry_can_choose_another_arrangement() {
    let bytes = amazing_grace().encode_to_vec();
    let song = read_song(&bytes, "file", Some("plain")).expect("reads");
    assert_eq!(labels(&song.item), ["Verse 1", "Verse 1", "Verse 2"]);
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

fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "openpresenter-import-propresenter-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("creates a folder");
    folder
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

fn playlist_entry_song(name: &str, url: &str, arrangement: Option<&str>) -> proto::PlaylistItem {
    proto::PlaylistItem {
        name: name.into(),
        presentation: Some(proto::PlaylistPresentation {
            document_path: Some(proto::Url {
                absolute_string: url.into(),
                relative_path: String::new(),
            }),
            arrangement: arrangement.and_then(uuid),
        }),
        ..Default::default()
    }
}

fn playlist_document(entries: Vec<proto::PlaylistItem>) -> proto::PlaylistDocument {
    // As ProPresenter writes it: a root folder holding the playlist.
    proto::PlaylistDocument {
        root_node: Some(proto::Playlist {
            name: "root".into(),
            playlists: Some(proto::PlaylistArray {
                playlists: vec![proto::Playlist {
                    name: "Sunday Service".into(),
                    playlists: None,
                    items: Some(proto::PlaylistItems { items: entries }),
                }],
            }),
            items: None,
        }),
    }
}

fn sunday_entries() -> Vec<proto::PlaylistItem> {
    vec![
        proto::PlaylistItem {
            name: "Worship".into(),
            header: Some(proto::Header {
                color: Some(proto::Color {
                    red: 0.0,
                    green: 0.0,
                    blue: 1.0,
                    alpha: 1.0,
                }),
            }),
            ..Default::default()
        },
        playlist_entry_song(
            "Amazing Grace",
            "file:///Users/someone/Documents/ProPresenter/Libraries/Default/Amazing%20Grace.pro",
            Some("plain"),
        ),
        playlist_entry_song("Missing", "file:///Library/Missing.pro", None),
        proto::PlaylistItem {
            name: "Welcome".into(),
            cue: Some(cue("w", "Welcome!")),
            ..Default::default()
        },
        proto::PlaylistItem {
            name: "Placeholder".into(),
            placeholder: Some(proto::Placeholder { linked_data: None }),
            ..Default::default()
        },
    ]
}

fn check_sunday(playlist: &Playlist) {
    assert_eq!(playlist.name, "Sunday Service");
    let items = &playlist.presentation.items;
    assert_eq!(items.len(), 3, "header, song and the single slide");
    assert!(items[0].is_divider());
    assert_eq!(items[0].title, "Worship");
    assert_eq!(
        items[0].kind,
        model::ItemKind::Divider {
            color: Color::rgba(0, 0, 255, 255)
        }
    );
    assert_eq!(items[1].title, "Amazing Grace");
    // The playlist chose the "plain" arrangement.
    assert_eq!(labels(&items[1]), ["Verse 1", "Verse 1", "Verse 2"]);
    assert_eq!(items[2].title, "Welcome");
    assert_eq!(texts(&items[2]), ["Welcome!"]);
    assert_eq!(playlist.problems.len(), 2, "{:?}", playlist.problems);
    assert!(playlist.problems[0].contains("“Missing” wasn't found"));
    assert!(playlist.problems[1].contains("“Placeholder” is an empty placeholder"));
}

#[test]
fn reads_an_exported_proplaylist_archive() {
    let folder = temporary_folder("archive");
    let path = folder.join("Sunday Service.proplaylist");
    let file = std::fs::File::create(&path).expect("creates");
    let mut archive = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    archive.start_file("data", options).expect("adds");
    archive
        .write_all(&playlist_document(sunday_entries()).encode_to_vec())
        .expect("writes");
    archive
        .start_file(
            "Users/someone/Documents/ProPresenter/Libraries/Default/Amazing Grace.pro",
            options,
        )
        .expect("adds");
    archive
        .write_all(&amazing_grace().encode_to_vec())
        .expect("writes");
    archive.finish().expect("finishes");

    let playlist = read_playlist_file(&path).expect("reads");
    check_sunday(&playlist);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn reads_an_unzipped_playlist_with_songs_on_disk() {
    let folder = temporary_folder("on-disk");
    let song = folder.join("Amazing Grace.pro");
    std::fs::write(&song, amazing_grace().encode_to_vec()).expect("writes");
    let mut entries = sunday_entries();
    // file:///Users/… on macOS and Linux, file:///C:/Users/… on Windows.
    let path_text = song
        .to_string_lossy()
        .replace('\\', "/")
        .replace(' ', "%20");
    let slash = if path_text.starts_with('/') { "" } else { "/" };
    let url = format!("file://{slash}{path_text}");
    entries[1] = playlist_entry_song("Amazing Grace", &url, Some("plain"));
    let path = folder.join("Sunday Service");
    std::fs::write(&path, playlist_document(entries).encode_to_vec()).expect("writes");

    let playlist = read_playlist_file(&path).expect("reads");
    check_sunday(&playlist);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn other_files_are_not_playlists() {
    let folder = temporary_folder("not-a-playlist");
    let path = folder.join("notes.proplaylist");
    std::fs::write(&path, b"PK but not really a zip").expect("writes");
    assert!(matches!(
        read_playlist_file(&path),
        Err(ImportError::NotAPlaylist(_))
    ));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn urls_are_decoded() {
    let url = proto::Url {
        absolute_string: "file:///Users/me/My%20Songs/It%27s%20Well.pro".into(),
        relative_path: String::new(),
    };
    assert_eq!(url_file_name(&url).as_deref(), Some("It's Well.pro"));
    assert_eq!(
        url_to_path(&url),
        Some(PathBuf::from("/Users/me/My Songs/It's Well.pro"))
    );
    let windows = proto::Url {
        absolute_string: "file:///C:/Users/me/Song.pro".into(),
        relative_path: String::new(),
    };
    assert_eq!(
        url_to_path(&windows),
        Some(PathBuf::from("C:/Users/me/Song.pro"))
    );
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

/// Real ProPresenter files that can't be committed (they're copyrighted):
/// set `OPENPRESENTER_PROPRESENTER_SAMPLES` to a folder of `.pro` and
/// `.proplaylist` files to check that each imports without errors, missing
/// songs or empty decks. Skipped when the variable isn't set (as in CI).
#[test]
fn real_sample_files_import_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_PROPRESENTER_SAMPLES") else {
        return;
    };
    let folder = PathBuf::from(folder);
    let mut checked = 0;
    for path in find_songs(&folder) {
        let song = read_song_file(&path).expect("each song imports");
        assert!(
            !song.item.slides.is_empty(),
            "{} has slides",
            path.display()
        );
        checked += 1;
    }
    let entries = std::fs::read_dir(&folder).expect("the samples folder exists");
    for path in entries.flatten().map(|entry| entry.path()) {
        if is_playlist_file(&path) {
            let playlist = read_playlist_file(&path).expect("each playlist imports");
            assert!(
                playlist.problems.is_empty(),
                "{}: {:?}",
                path.display(),
                playlist.problems
            );
            assert!(!playlist.presentation.items.is_empty());
            checked += 1;
        }
    }
    assert!(
        checked > 0,
        "no .pro or .proplaylist files in {}",
        folder.display()
    );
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
