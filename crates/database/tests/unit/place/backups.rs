use super::{backups_in, make_backup};
use crate::Database;
use crate::error::DbError;
use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::test_support::{TestFolder, add_video, has_video, make_library, video_file};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

fn back_up(library: &Path, folder: &Path, keep: usize) -> Option<PathBuf> {
    make_backup(library, folder, keep, &mut |_| ControlFlow::Continue(())).expect("backs up")
}

/// Gives a backup an earlier date, as two in one second share a name.
fn date(file: &Path, day: u32) -> PathBuf {
    let dated = file.with_file_name(format!("OpenPresenter 2020-01-{day:02} 10-00-00.db"));
    std::fs::rename(file, &dated).expect("renames");
    dated
}

#[test]
fn an_unchanged_library_is_not_backed_up_again() {
    let test = TestFolder::new("backup-unchanged");
    let (library, folder) = (test.0.join("library"), test.0.join("backups"));
    make_library(&library, "one", &['a']);
    let first = back_up(&library, &folder, 10).expect("the first");
    assert!(has_video(&folder, 'a'));
    assert_eq!(backups_in(&folder).len(), 1);
    date(&first, 1);
    assert_eq!(back_up(&library, &folder, 10), None);

    // Written to, but with nothing new in it.
    let database = Database::open(&library.join(FILE_NAME)).expect("opens");
    database.set_setting("name", "two").expect("saves");
    database.set_setting("name", "one").expect("saves");
    assert_eq!(back_up(&library, &folder, 10), None);

    database.set_setting("name", "two").expect("saves");
    assert!(back_up(&library, &folder, 10).is_some());
    let left = std::fs::read_dir(&folder).expect("reads").count();
    assert_eq!(left, 3, "two backups and the media folder");
}

#[test]
fn old_backups_go_and_their_videos_with_them() {
    let test = TestFolder::new("backup-old");
    let (library, folder) = (test.0.join("library"), test.0.join("backups"));
    make_library(&library, "1", &['a', 'b']);
    date(&back_up(&library, &folder, 2).expect("a backup"), 1);
    let database = Database::open(&library.join(FILE_NAME)).expect("opens");
    database.clear_media().expect("clears");
    add_video(&database, &library, 'b');
    date(&back_up(&library, &folder, 2).expect("a backup"), 2);
    assert!(has_video(&folder, 'a'), "the first backup uses it");
    database.set_setting("name", "3").expect("saves");
    back_up(&library, &folder, 2).expect("a backup");

    let backups = backups_in(&folder);
    assert_eq!(backups.len(), 2);
    assert!(backups[0].made > backups[1].made, "newest first");
    assert!(!folder.join(MEDIA_FOLDER).join(video_file('a')).exists());
    assert!(has_video(&folder, 'b'));
}

#[test]
fn a_canceled_backup_leaves_nothing_to_restore() {
    let test = TestFolder::new("backup-canceled");
    let (library, folder) = (test.0.join("library"), test.0.join("backups"));
    make_library(&library, "one", &['a']);
    let canceled = make_backup(&library, &folder, 10, &mut |_| ControlFlow::Break(()));
    assert!(matches!(canceled, Err(DbError::Canceled)));
    assert!(backups_in(&folder).is_empty());
    assert!(back_up(&library, &folder, 10).is_some());
}

#[test]
fn other_files_are_not_backups_and_stay() {
    let test = TestFolder::new("backup-others");
    let (library, folder) = (test.0.join("library"), test.0.join("backups"));
    make_library(&library, "one", &[]);
    std::fs::create_dir_all(&folder).expect("a folder");
    let other = folder.join("OpenPresenter notes.db");
    std::fs::write(&other, "mine").expect("writes");
    back_up(&library, &folder, 1).expect("a backup");
    assert_eq!(backups_in(&folder).len(), 1);
    assert!(other.exists());
}
