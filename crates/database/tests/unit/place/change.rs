use super::LibraryChange;
use crate::Database;
use crate::error::DbError;
use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::backups::{backups_in, make_backup};
use crate::place::location::Place;
use crate::place::test_support::{TestFolder, add_video, has_video, make_library, name_of};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

fn prepare(place: &Place, change: &LibraryChange) -> Result<(), DbError> {
    place.prepare(change, &mut |_| ControlFlow::Continue(()))
}

/// The whole change, as a restart does it.
fn change(place: &Place, change: &LibraryChange) {
    prepare(place, change).expect("prepares");
    place.start_change(change).expect("writes it down");
    assert!(place.is_changing());
    let finished = place.finish_change().expect("one waits").expect("finishes");
    assert_eq!(&finished, change);
    assert!(!place.is_changing());
    assert!(place.finish_change().is_none());
}

/// The folder a replaced library was kept in.
fn kept(folder: &Path) -> PathBuf {
    std::fs::read_dir(folder)
        .expect("reads")
        .flatten()
        .find(|entry| entry.file_name().to_string_lossy().starts_with("Replaced"))
        .expect("kept")
        .path()
}

#[test]
fn a_library_moves_away_and_back() {
    let test = TestFolder::new("move");
    let place = test.place();
    let home = place.default_folder().to_path_buf();
    make_library(&home, "songs", &['a']);
    std::fs::write(home.join("other.txt"), "not the library's").expect("writes");
    let new = test.0.join("Drive").join("OpenPresenter Library");
    change(&place, &LibraryChange::Move(new.clone()));
    assert_eq!(place.folder(), new);
    assert_eq!(name_of(&new).as_deref(), Some("songs"));
    assert!(has_video(&new, 'a'));
    assert!(!home.join(FILE_NAME).exists());
    assert!(!home.join(MEDIA_FOLDER).exists());
    assert!(home.join("other.txt").exists());

    change(&place, &LibraryChange::Move(home.clone()));
    assert_eq!(place.chosen_folder(), None);
    assert_eq!(name_of(&home).as_deref(), Some("songs"));
    assert!(has_video(&home, 'a'));
    assert!(!new.exists(), "its empty folder goes");
}

#[test]
fn what_changed_after_preparing_moves_too() {
    let test = TestFolder::new("move-late");
    let (place, new) = (test.place(), test.0.join("new"));
    make_library(&place.folder(), "before", &['a']);
    let move_it = LibraryChange::Move(new.clone());
    prepare(&place, &move_it).expect("prepares");
    make_library(&place.folder(), "after", &['b']);
    place.start_change(&move_it).expect("writes it down");
    place.finish_change().expect("one waits").expect("finishes");
    assert_eq!(name_of(&new).as_deref(), Some("after"));
    assert!(has_video(&new, 'a') && has_video(&new, 'b'));
}

#[test]
fn a_replaced_library_is_kept_beside_it() {
    let test = TestFolder::new("move-replace");
    let (place, new) = (test.place(), test.0.join("new"));
    make_library(&place.folder(), "ours", &['a']);
    make_library(&new, "theirs", &['b']);
    assert!(place.library_in(&new).expect("checks"));
    change(&place, &LibraryChange::Move(new.clone()));
    assert_eq!(name_of(&new).as_deref(), Some("ours"));
    assert!(has_video(&new, 'a') && !has_video(&new, 'b'));
    let kept = kept(&new);
    assert_eq!(name_of(&kept).as_deref(), Some("theirs"));
    assert!(has_video(&kept, 'b'));
}

#[test]
fn another_library_is_used_and_the_present_one_stays() {
    let test = TestFolder::new("use");
    let (place, new) = (test.place(), test.0.join("new"));
    make_library(&place.folder(), "ours", &[]);
    make_library(&new, "theirs", &[]);
    change(&place, &LibraryChange::Use(new.clone()));
    assert_eq!(place.folder(), new);
    assert_eq!(name_of(&new).as_deref(), Some("theirs"));
    assert_eq!(name_of(place.default_folder()).as_deref(), Some("ours"));
}

#[test]
fn a_move_that_stops_or_is_canceled_changes_nothing() {
    let test = TestFolder::new("move-canceled");
    let (place, new) = (test.place(), test.0.join("new"));
    make_library(&place.folder(), "ours", &['a']);
    let move_it = LibraryChange::Move(new.clone());
    let stopped = place.prepare(&move_it, &mut |_| ControlFlow::Break(()));
    assert!(matches!(stopped, Err(DbError::Canceled)));
    assert!(!new.exists());

    prepare(&place, &move_it).expect("prepares");
    place.start_change(&move_it).expect("writes it down");
    place.cancel_change(&move_it);
    assert!(!place.is_changing() && !new.exists());
    assert_eq!(name_of(&place.folder()).as_deref(), Some("ours"));
    assert!(has_video(&place.folder(), 'a'));

    let inside = LibraryChange::Move(place.folder().join(MEDIA_FOLDER).join("new"));
    assert!(prepare(&place, &inside).is_err());
}

#[test]
fn a_move_cut_short_after_the_switch_is_finished() {
    let test = TestFolder::new("move-cut-short");
    let (place, new) = (test.place(), test.0.join("new"));
    let home = place.default_folder().to_path_buf();
    make_library(&home, "old copy", &['a']);
    place
        .start_change(&LibraryChange::Move(new.clone()))
        .expect("writes it down");
    // As if it stopped just after the new place was written down.
    make_library(&new, "new copy", &['a']);
    place.choose(&new).expect("switches");
    place.finish_change().expect("one waits").expect("finishes");
    assert_eq!(name_of(&new).as_deref(), Some("new copy"));
    assert!(!home.join(FILE_NAME).exists());
}

#[test]
fn a_move_that_fails_at_the_end_keeps_the_library() {
    let test = TestFolder::new("move-fails");
    let (place, blocked) = (test.place(), test.0.join("a file"));
    make_library(&place.folder(), "ours", &[]);
    std::fs::write(&blocked, "in the way").expect("writes");
    place
        .start_change(&LibraryChange::Move(blocked.join("new")))
        .expect("writes it down");
    assert!(place.finish_change().expect("one waits").is_err());
    assert!(!place.is_changing(), "not tried again at every start");
    assert_eq!(name_of(&place.folder()).as_deref(), Some("ours"));
}

#[test]
fn a_backup_is_restored_and_the_present_library_is_backed_up() {
    let test = TestFolder::new("restore");
    let (place, backups) = (test.place(), test.0.join("backups"));
    let library = place.folder();
    make_library(&library, "then", &['a']);
    let backup = make_backup(&library, &backups, 1, &mut |_| ControlFlow::Continue(()))
        .expect("backs up")
        .expect("a backup");
    let dated = backup.with_file_name("OpenPresenter 2020-01-01 10-00-00.db");
    std::fs::rename(&backup, &dated).expect("renames");
    {
        let database = Database::open(&library.join(FILE_NAME)).expect("opens");
        database.purge_videos(&[]).expect("purges");
        database.set_setting("name", "now").expect("saves");
        add_video(&database, &library, 'b');
        std::fs::remove_dir_all(library.join(MEDIA_FOLDER)).expect("deletes");
        add_video(&database, &library, 'b');
    }
    change(&place, &LibraryChange::Restore(dated.clone()));
    assert_eq!(name_of(&library).as_deref(), Some("then"));
    assert!(has_video(&library, 'a'));
    assert!(dated.exists(), "it can be restored again");
    let newest = &backups_in(&backups)[0].file;
    let database = Database::open(newest).expect("opens");
    let name = database.setting("name").expect("reads");
    assert_eq!(name.as_deref(), Some("now"));
    assert!(has_video(&backups, 'b'));
}

#[test]
fn a_damaged_library_can_be_restored() {
    let test = TestFolder::new("restore-damaged");
    let (place, backups) = (test.place(), test.0.join("backups"));
    let library = place.folder();
    make_library(&library, "good", &[]);
    let backup = make_backup(&library, &backups, 1, &mut |_| ControlFlow::Continue(()))
        .expect("backs up")
        .expect("a backup");
    std::fs::write(library.join(FILE_NAME), "damaged beyond repair").expect("writes");
    change(&place, &LibraryChange::Restore(backup));
    assert_eq!(name_of(&library).as_deref(), Some("good"));
    let aside = std::fs::read_dir(&library)
        .expect("reads")
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().contains("-damaged-"));
    assert!(aside, "nothing is thrown away");
}

/// A good backup, and backups that can't be restored: an earlier build's,
/// cut short, and not a database at all.
fn bad_backups(library: &Path, backups: &Path) -> (PathBuf, Vec<(PathBuf, &'static str)>) {
    let good = make_backup(library, backups, usize::MAX, &mut |_| {
        ControlFlow::Continue(())
    })
    .expect("backs up")
    .expect("a backup");
    let bytes = std::fs::read(&good).expect("reads");
    let earlier = backups.join("OpenPresenter 2020-01-01 10-00-00.db");
    std::fs::copy(&good, &earlier).expect("copies");
    let connection = rusqlite::Connection::open(&earlier).expect("opens");
    connection
        .execute_batch("ALTER TABLE images DROP COLUMN name;")
        .expect("makes an earlier one");
    drop(connection);
    let cut_short = backups.join("OpenPresenter 2020-01-02 10-00-00.db");
    std::fs::write(&cut_short, &bytes[..bytes.len() / 2]).expect("writes");
    let not_one = backups.join("OpenPresenter 2020-01-03 10-00-00.db");
    std::fs::write(&not_one, b"not a database at all".repeat(100)).expect("writes");
    let bad = vec![
        (earlier, "earlier"),
        (cut_short, "damaged"),
        (not_one, "not a library"),
    ];
    (good, bad)
}

#[test]
fn a_bad_backup_is_refused_before_anything_changes() {
    let test = TestFolder::new("restore-bad");
    let (place, backups) = (test.place(), test.0.join("backups"));
    let library = place.folder();
    make_library(&library, "now", &[]);
    let (_, bad) = bad_backups(&library, &backups);
    for (backup, why) in bad {
        let made = backups_in(&backups).len();
        let error = prepare(&place, &LibraryChange::Restore(backup.clone())).expect_err("refused");
        let refused = match why {
            "earlier" => matches!(error, DbError::EarlierBackup),
            "damaged" => matches!(error, DbError::DamagedBackup),
            _ => matches!(error, DbError::NotALibrary(_)),
        };
        assert!(refused, "{}: {error}", backup.display());
        assert!(!place.is_changing());
        assert_eq!(backups_in(&backups).len(), made, "no backup made for it");
        assert_eq!(name_of(&library).as_deref(), Some("now"));
    }
}

#[test]
fn a_backup_that_went_bad_after_it_was_chosen_never_replaces_the_library() {
    let test = TestFolder::new("restore-went-bad");
    let (place, backups) = (test.place(), test.0.join("backups"));
    let library = place.folder();
    make_library(&library, "now", &[]);
    let (good, spoiled) = bad_backups(&library, &backups);
    for (bad, _) in spoiled {
        let chosen = backups.join("OpenPresenter 2021-01-01 10-00-00.db");
        std::fs::copy(&good, &chosen).expect("copies");
        let restore = LibraryChange::Restore(chosen.clone());
        prepare(&place, &restore).expect("prepares");
        place.start_change(&restore).expect("writes it down");
        // Before the restart: the copy and the backup are replaced by bad
        // ones (a full drive, another program).
        let incoming = library.join("openpresenter-incoming").join(FILE_NAME);
        std::fs::copy(&bad, &incoming).expect("spoils the copy");
        std::fs::copy(&bad, &chosen).expect("spoils the backup");
        let finished = place.finish_change().expect("one waits");
        assert!(finished.is_err(), "{}", bad.display());
        assert!(!place.is_changing());
        assert_eq!(name_of(&library).as_deref(), Some("now"));
        std::fs::remove_file(&chosen).expect("tidies");
    }
}
