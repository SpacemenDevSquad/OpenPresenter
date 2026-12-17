use crate::error::DbError;
use crate::library::categories::CategoryFilter;
use crate::library::decks::OnSameTitle;
use crate::test_support::{database, deck, titles};

#[test]
fn categories_filter_and_deleting_one_keeps_its_decks() {
    let database = database();
    database
        .add_deck(&deck("Hymn", Some("Hymns"), &["a"]), OnSameTitle::Skip)
        .expect("adds");
    database
        .add_deck(&deck("Loose", None, &["b"]), OnSameTitle::Skip)
        .expect("adds");
    let hymns = database
        .category_named("hymns")
        .expect("finds, ignoring case");
    let categories = database.categories().expect("lists");
    assert_eq!(categories.len(), 1);
    assert_eq!(categories[0].deck_count, 1);

    assert_eq!(
        titles(
            &database
                .search("", CategoryFilter::Category(hymns))
                .expect("lists")
        ),
        ["Hymn"]
    );
    assert_eq!(
        titles(&database.search("", CategoryFilter::All).expect("lists")),
        ["Hymn", "Loose"]
    );

    database.delete_category(hymns).expect("deletes");
    assert_eq!(database.deck_count().expect("counts"), 2, "decks stay");
    assert!(
        database
            .deck(1)
            .expect("reads")
            .is_some_and(|deck| deck.category.is_none())
    );
}

#[test]
fn rename_category_and_reject_empty_names() {
    let database = database();
    let id = database.category_named("Hymns").expect("creates");
    database.rename_category(id, "Old Hymns").expect("renames");
    assert_eq!(database.categories().expect("lists")[0].name, "Old Hymns");
    assert!(matches!(
        database.category_named("  "),
        Err(DbError::EmptyName)
    ));
}

#[test]
fn clear_deletes_decks_but_keeps_categories() {
    let database = database();
    database
        .add_deck(&deck("Hymn", Some("Hymns"), &["a"]), OnSameTitle::Skip)
        .expect("adds");
    database.clear_library().expect("clears");
    assert_eq!(database.deck_count().expect("counts"), 0);
    assert!(
        database
            .search("a", CategoryFilter::All)
            .expect("searches")
            .is_empty()
    );
    assert_eq!(database.categories().expect("lists").len(), 1);
}
