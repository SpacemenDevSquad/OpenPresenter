use crate::Database;
use crate::error::DbError;
use crate::paths::FILE_NAME;
use crate::prerelease::set_aside_prerelease_at;
use rusqlite::Connection;

#[test]
fn a_prerelease_database_is_refused_and_set_aside() {
    let folder = std::env::temp_dir().join(format!("opdb-prerelease-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join(FILE_NAME);
    // A pre-release database: a schema version, no application id.
    let raw = Connection::open(&path).expect("opens raw");
    raw.execute_batch(
        "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO settings VALUES ('old', 'value');
             PRAGMA user_version = 22;",
    )
    .expect("makes an old database");
    drop(raw);
    assert!(matches!(Database::open(&path), Err(DbError::Damaged)));

    let aside = set_aside_prerelease_at(&path)
        .expect("sets aside")
        .expect("was set aside");
    assert!(!path.exists());
    let name = aside
        .file_name()
        .expect("named")
        .to_string_lossy()
        .into_owned();
    assert!(name.starts_with("openpresenter-damaged-"), "{name}");
    let kept = Connection::open(&aside).expect("still there");
    let value: String = kept
        .query_row("SELECT value FROM settings", [], |row| row.get(0))
        .expect("nothing was deleted");
    assert_eq!(value, "value");

    let database = Database::open(&path).expect("a new one");
    assert_eq!(database.deck_count().expect("counts"), 0);
    drop(database);
    assert_eq!(
        set_aside_prerelease_at(&path).expect("checks"),
        None,
        "1.0's stays"
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_database_from_an_earlier_build_with_other_tables_is_set_aside() {
    let folder = std::env::temp_dir().join(format!("opdb-earlier-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join(FILE_NAME);
    drop(Database::open(&path).expect("a current one"));
    assert_eq!(
        set_aside_prerelease_at(&path).expect("checks"),
        None,
        "the same tables stay"
    );

    // Version 1 as an earlier build made it: pictures without names.
    let raw = Connection::open(&path).expect("opens raw");
    raw.execute_batch("ALTER TABLE images DROP COLUMN name;")
        .expect("makes an earlier one");
    drop(raw);
    let aside = set_aside_prerelease_at(&path)
        .expect("sets aside")
        .expect("was set aside");
    assert!(!path.exists());
    assert!(aside.exists(), "kept beside it");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn checking_the_tables_is_quick() {
    let folder = std::env::temp_dir().join(format!("opdb-quick-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temp folder");
    let path = folder.join(FILE_NAME);
    drop(Database::open(&path).expect("a current one"));
    let started = std::time::Instant::now();
    assert_eq!(set_aside_prerelease_at(&path).expect("checks"), None);
    let elapsed = started.elapsed();
    eprintln!("checking the library took {elapsed:?}");
    assert!(
        elapsed < std::time::Duration::from_millis(50),
        "{elapsed:?}"
    );
    let _ = std::fs::remove_dir_all(folder);
}
