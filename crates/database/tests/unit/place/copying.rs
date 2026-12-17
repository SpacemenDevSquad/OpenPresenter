use super::{check_library, copy_database, copy_media, media_files};
use crate::Database;
use crate::error::DbError;
use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::test_support::{TestFolder, has_video, make_library, name_of, video_file};
use std::ops::ControlFlow;
use std::path::PathBuf;

#[test]
fn a_library_in_use_is_copied_with_its_latest_changes() {
    let test = TestFolder::new("copy");
    let (from, to) = (test.0.join("from"), test.0.join("to"));
    make_library(&from, "old", &[]);
    let open = Database::open(&from.join(FILE_NAME)).expect("opens");
    // Still in the write-ahead log.
    open.set_setting("name", "new").expect("saves");
    std::fs::create_dir_all(&to).expect("a folder");
    copy_database(&from.join(FILE_NAME), &to.join(FILE_NAME)).expect("copies");
    check_library(&to.join(FILE_NAME)).expect("a library");
    assert_eq!(name_of(&to).as_deref(), Some("new"));
}

#[test]
fn other_files_are_not_libraries() {
    let test = TestFolder::new("not-a-library");
    let file = test.0.join("other.db");
    let refused = |file: &PathBuf| matches!(check_library(file), Err(DbError::NotALibrary(_)));
    assert!(refused(&file), "missing");
    assert!(!file.exists(), "and not made");
    std::fs::write(&file, "Not a database at all, just some words.").expect("writes");
    assert!(refused(&file));
    std::fs::remove_file(&file).expect("deletes");
    rusqlite::Connection::open(&file)
        .and_then(|raw| raw.execute_batch("CREATE TABLE other (a)"))
        .expect("another program's");
    assert!(refused(&file));
}

#[test]
fn media_is_copied_once_and_can_be_stopped() {
    let test = TestFolder::new("copy-media");
    let (from, to) = (test.0.join("from"), test.0.join("to"));
    make_library(&from, "two videos", &['a', 'b']);
    let files = media_files(&from.join(FILE_NAME)).expect("lists");
    assert_eq!(files.len(), 2);
    let (from_media, to_media) = (from.join(MEDIA_FOLDER), to.join(MEDIA_FOLDER));
    let stopped = copy_media(&from_media, &to_media, &files, false, &mut |_| {
        ControlFlow::Break(())
    });
    assert!(matches!(stopped, Err(DbError::Canceled)));
    let mut count = 0;
    let mut copy = |files: &[PathBuf]| {
        copy_media(&from_media, &to_media, files, false, &mut |_| {
            count += 1;
            ControlFlow::Continue(())
        })
        .expect("copies");
    };
    copy(&files);
    copy(&files);
    copy(&[PathBuf::from("missing.mp4")]);
    assert_eq!(count, 2, "each only once");
    assert!(has_video(&to, 'a') && has_video(&to, 'b'));
}

#[test]
fn files_outside_the_media_folder_are_never_touched() {
    let test = TestFolder::new("outside");
    make_library(&test.0, "odd", &['a']);
    let raw = rusqlite::Connection::open(test.0.join(FILE_NAME)).expect("opens raw");
    raw.execute(
        "INSERT INTO media (id, kind, width, height, duration_ms, file, source, state, name)
         SELECT 'x', kind, width, height, duration_ms, '../secret', source, state, name FROM media",
        [],
    )
    .expect("adds");
    let files = media_files(&test.0.join(FILE_NAME)).expect("lists");
    assert_eq!(files, [PathBuf::from(video_file('a'))]);
}
