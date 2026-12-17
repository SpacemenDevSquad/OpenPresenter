use crate::error::DbError;
use crate::library::categories::CategoryFilter;
use crate::library::decks::{Added, OnSameTitle};
use crate::test_support::{database, deck, titles};
use model::{Slide, SlideSize};

#[test]
fn decks_round_trip_with_their_category() {
    let database = database();
    let original = deck(
        "Amazing Grace",
        Some("Hymns"),
        &["Amazing grace", "Was blind"],
    );
    let Added::New(id) = database
        .add_deck(&original, OnSameTitle::Skip)
        .expect("adds")
    else {
        panic!("should be new");
    };
    assert_eq!(database.deck(id).expect("reads"), Some(original));
    assert_eq!(database.deck_count().expect("counts"), 1);
}

#[test]
fn same_titles_ignore_case_and_spaces() {
    let database = database();
    database
        .add_deck(&deck("Amazing Grace", None, &["v1"]), OnSameTitle::Skip)
        .expect("adds");
    assert!(
        database
            .deck_with_title("  amazing   GRACE ")
            .expect("looks up")
            .is_some()
    );
    assert_eq!(
        database
            .add_deck(&deck("amazing grace", None, &["v2"]), OnSameTitle::Skip)
            .expect("adds"),
        Added::Skipped
    );
}

#[test]
fn overwrite_replaces_in_place() {
    let database = database();
    let Added::New(id) = database
        .add_deck(&deck("Deck", None, &["old"]), OnSameTitle::Skip)
        .expect("adds")
    else {
        panic!("should be new");
    };
    assert_eq!(
        database
            .add_deck(&deck("Deck", Some("New"), &["new"]), OnSameTitle::Overwrite)
            .expect("adds"),
        Added::Overwrote(id)
    );
    let stored = database.deck(id).expect("reads").expect("exists");
    assert_eq!(
        stored.slides,
        vec![Slide::from_text("new", SlideSize::default())]
    );
    assert_eq!(stored.category.as_deref(), Some("New"));
    assert_eq!(database.deck_count().expect("counts"), 1);
}

#[test]
fn keep_both_numbers_the_new_deck() {
    let database = database();
    for _ in 0..3 {
        database
            .add_deck(&deck("Deck", None, &["x"]), OnSameTitle::KeepBoth)
            .expect("adds");
    }
    let all = database.search("", CategoryFilter::All).expect("lists");
    assert_eq!(titles(&all), ["Deck", "Deck (2)", "Deck (3)"]);
}

#[test]
fn duplicates_are_numbered_and_keep_the_category() {
    let database = database();
    let Added::New(original) = database
        .add_deck(&deck("Grace", Some("Hymns"), &["words"]), OnSameTitle::Skip)
        .expect("adds")
    else {
        panic!("should be new");
    };
    let first = database
        .duplicate_deck(original)
        .expect("duplicates")
        .expect("exists");
    let second = database
        .duplicate_deck(first)
        .expect("duplicates")
        .expect("exists");
    let title = |id| database.deck(id).expect("reads").expect("exists").title;
    assert_eq!(title(first), "Grace [1]");
    assert_eq!(title(second), "Grace [2]");
    let copy = database.deck(second).expect("reads").expect("exists");
    assert_eq!(copy.category.as_deref(), Some("Hymns"));
    assert_eq!(database.duplicate_deck(9999).expect("reads"), None);
}

#[test]
fn decks_can_be_renamed_but_not_to_a_taken_title() {
    let database = database();
    let Added::New(first) = database
        .add_deck(&deck("First", None, &["a"]), OnSameTitle::Skip)
        .expect("adds")
    else {
        panic!("should be new");
    };
    database
        .add_deck(&deck("Second", None, &["b"]), OnSameTitle::Skip)
        .expect("adds");
    database.rename_deck(first, "  Renamed ").expect("renames");
    assert_eq!(
        database.deck(first).expect("reads").expect("exists").title,
        "Renamed"
    );
    assert!(database.deck_with_title("renamed").expect("reads") == Some(first));
    // Changing only the capitals of its own title is fine.
    database.rename_deck(first, "RENAMED").expect("renames");
    assert!(matches!(
        database.rename_deck(first, "second"),
        Err(DbError::TitleTaken(_))
    ));
    assert!(matches!(
        database.rename_deck(first, "  "),
        Err(DbError::EmptyName)
    ));
}
