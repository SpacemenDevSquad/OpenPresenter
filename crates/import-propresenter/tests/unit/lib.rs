use crate::paths::is_playlist_file;
use crate::playlist::read_playlist_file;
use crate::song::{find_songs, read_song_file};
use std::path::PathBuf;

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
