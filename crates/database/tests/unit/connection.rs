use crate::Database;
use crate::error::DbError;
use crate::library::decks::OnSameTitle;
use crate::paths::FILE_NAME;
use crate::prerelease::versions;
use crate::schema::APPLICATION_ID;
use crate::test_support::{database, deck};
use rusqlite::Connection;

#[test]
fn a_failed_transaction_saves_nothing() {
    let database = database();
    let result = database.in_transaction(|database| {
        database.add_deck(&deck("A", None, &["a"]), OnSameTitle::Skip)?;
        Err::<(), _>(DbError::EmptyName)
    });
    assert!(result.is_err());
    assert_eq!(database.deck_count().expect("counts"), 0);
}

#[test]
fn a_newer_schema_is_refused_and_changes_by_others_are_noticed() {
    let folder = std::env::temp_dir().join(format!("op-db-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.join(FILE_NAME);

    let output = Database::open(&path).expect("opens");
    let operator = Database::open(&path).expect("opens a second connection");
    let before = output.data_version().expect("reads");
    operator.add_display("PJ", "Audience").expect("writes");
    assert_ne!(
        output.data_version().expect("reads"),
        before,
        "other app's change seen"
    );
    assert_eq!(output.display_setup().expect("reads").labels(), ["PJ"]);
    drop((output, operator));

    let raw = Connection::open(&path).expect("opens raw");
    raw.execute_batch("PRAGMA user_version = 99")
        .expect("bumps");
    drop(raw);
    assert!(matches!(
        Database::open(&path),
        Err(DbError::NewerSchema(99))
    ));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_new_database_is_marked_as_version_1() {
    let database = Database::open_in_memory().expect("opens");
    assert_eq!(
        versions(&database.connection).expect("reads"),
        (1, APPLICATION_ID)
    );
}
