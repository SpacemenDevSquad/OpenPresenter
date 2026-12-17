//! Libraries in folders of their own, for the tests of `place/`.

use crate::Database;
use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::location::Place;
use model::{MediaId, MediaKind, MediaState, StoredMedia};
use std::path::{Path, PathBuf};

/// A folder for one test, deleted at its end.
pub(crate) struct TestFolder(pub(crate) PathBuf);

impl TestFolder {
    pub(crate) fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("opdb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a temp folder");
        Self(folder)
    }

    /// A settings folder in it.
    pub(crate) fn place(&self) -> Place {
        Place::at(self.0.join("settings"))
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A library in `folder` with the setting "name", and a video for each of
/// `videos` (a hex digit).
pub(crate) fn make_library(folder: &Path, name: &str, videos: &[char]) {
    let database = Database::open(&folder.join(FILE_NAME)).expect("opens");
    database.set_setting("name", name).expect("saves");
    for video in videos {
        add_video(&database, folder, *video);
    }
}

pub(crate) fn add_video(database: &Database, folder: &Path, video: char) {
    let file = video_file(video);
    std::fs::create_dir_all(folder.join(MEDIA_FOLDER)).expect("a media folder");
    std::fs::write(
        folder.join(MEDIA_FOLDER).join(&file),
        format!("video {video}"),
    )
    .expect("writes");
    database
        .put_media(&StoredMedia {
            id: MediaId::from_hex(&video.to_string().repeat(32)).expect("an id"),
            width: 16,
            height: 9,
            duration_ms: 1,
            file,
            state: MediaState::Converted,
            name: "A video".into(),
            kind: MediaKind::Video,
        })
        .expect("records");
}

pub(crate) fn video_file(video: char) -> String {
    format!("{}.mp4", video.to_string().repeat(32))
}

/// The setting "name" of the library in `folder`.
pub(crate) fn name_of(folder: &Path) -> Option<String> {
    let file = folder.join(FILE_NAME);
    assert!(file.exists(), "no library in {}", folder.display());
    Database::open(&file)
        .expect("opens")
        .setting("name")
        .expect("reads")
}

pub(crate) fn has_video(folder: &Path, video: char) -> bool {
    std::fs::read_to_string(folder.join(MEDIA_FOLDER).join(video_file(video)))
        .is_ok_and(|text| text == format!("video {video}"))
}
