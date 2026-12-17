use crate::error::ImportError;
use crate::playlist::{Playlist, read_playlist_file};
use crate::proto;
use crate::song::read_song;
use crate::test_support::{amazing_grace, cue, labels, temporary_folder, texts, uuid};
use model::Color;
use prost::Message;
use std::io::Write;

#[test]
fn a_playlist_entry_can_choose_another_arrangement() {
    let bytes = amazing_grace().encode_to_vec();
    let song = read_song(&bytes, "file", Some("plain")).expect("reads");
    assert_eq!(labels(&song.item), ["Verse 1", "Verse 1", "Verse 2"]);
}

fn playlist_entry_song(
    name: &str,
    url: &str,
    arrangement: Option<&str>,
) -> proto::playlist::PlaylistItem {
    proto::playlist::PlaylistItem {
        name: name.into(),
        presentation: Some(proto::playlist::PlaylistPresentation {
            document_path: Some(proto::Url {
                absolute_string: url.into(),
                relative_path: String::new(),
            }),
            arrangement: arrangement.and_then(uuid),
        }),
        ..Default::default()
    }
}

fn playlist_document(
    entries: Vec<proto::playlist::PlaylistItem>,
) -> proto::playlist::PlaylistDocument {
    // As ProPresenter writes it: a root folder holding the playlist.
    proto::playlist::PlaylistDocument {
        root_node: Some(proto::playlist::Playlist {
            name: "root".into(),
            playlists: Some(proto::playlist::PlaylistArray {
                playlists: vec![proto::playlist::Playlist {
                    name: "Sunday Service".into(),
                    playlists: None,
                    items: Some(proto::playlist::PlaylistItems { items: entries }),
                }],
            }),
            items: None,
        }),
    }
}

fn sunday_entries() -> Vec<proto::playlist::PlaylistItem> {
    vec![
        proto::playlist::PlaylistItem {
            name: "Worship".into(),
            header: Some(proto::playlist::Header {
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
        proto::playlist::PlaylistItem {
            name: "Welcome".into(),
            cue: Some(cue("w", "Welcome!")),
            ..Default::default()
        },
        proto::playlist::PlaylistItem {
            name: "Placeholder".into(),
            placeholder: Some(proto::playlist::Placeholder { linked_data: None }),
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
