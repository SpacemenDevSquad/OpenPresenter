use super::{OWN_FOLDER, backup_folder_in, backups_in, make_backup};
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
    database.purge_videos(&[]).expect("purges");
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

#[test]
fn backups_get_a_folder_of_their_own() {
    let test = TestFolder::new("backup-folder");
    let own = test.0.join(OWN_FOLDER);
    assert_eq!(backup_folder_in(&test.0), own);
    assert_eq!(backup_folder_in(&own), own);
    let (library, renamed) = (test.0.join("library"), test.0.join("My backups"));
    make_library(&library, "one", &[]);
    back_up(&library, &renamed, 1).expect("a backup");
    assert_eq!(backup_folder_in(&renamed), renamed);
}

#[test]
fn nothing_is_made_where_a_drive_is_missing() {
    let test = TestFolder::new("backup-drive");
    make_library(&test.0, "one", &[]);
    let drive = test.0.join("Drive");
    let failed = make_backup(&test.0, &drive.join("backups"), 1, &mut |_| {
        ControlFlow::Continue(())
    });
    assert!(failed.is_err());
    assert!(!drive.exists());
}

#[test]
fn backups_keep_the_pictures_too() {
    let test = TestFolder::new("backup-pictures");
    let (library, folder) = (test.0.join("library"), test.0.join("backups"));
    make_library(&library, "one", &[]);
    let picture = crate::test_support::picture(b"a picture");
    let database = Database::open(&library.join(FILE_NAME)).expect("opens");
    database.put_image(&picture).expect("stores");
    back_up(&library, &folder, 10).expect("a backup");
    let backed_up = folder
        .join(MEDIA_FOLDER)
        .join(crate::paths::IMAGES_FOLDER)
        .join(format!("{}.webp", picture.id.as_str()));
    assert_eq!(std::fs::read(backed_up).expect("is there"), picture.bytes);
}
