//! Finding macros, props and timers by their random keys.

use super::Keyed;
use crate::Database;

fn add_macro(database: &Database, name: &str) -> i64 {
    database
        .add_macro(&model::Macro {
            name: name.into(),
            ..model::Macro::default()
        })
        .expect("adds")
}

#[test]
fn a_key_finds_its_macro_and_lists_keep_their_order() {
    let database = Database::open_in_memory().expect("opens");
    let walk_in = add_macro(&database, "Walk-in");
    let clear = add_macro(&database, "Clear");
    let keyed = database.keyed(Keyed::Macro).expect("lists");
    let names: Vec<&str> = keyed.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["Walk-in", "Clear"]);
    assert_ne!(keyed[0].key, keyed[1].key);
    assert_eq!(
        database
            .id_for_key(Keyed::Macro, keyed[1].key)
            .expect("finds"),
        Some(clear)
    );
    assert_eq!(keyed[0].id, walk_in);
}

#[test]
fn a_macro_made_after_one_is_deleted_has_another_key() {
    let database = Database::open_in_memory().expect("opens");
    let first = add_macro(&database, "Walk-in");
    let old_key = database.keyed(Keyed::Macro).expect("lists")[0].key;
    database.delete_macro(first).expect("deletes");
    // Often the same row id again: the key tells them apart.
    add_macro(&database, "Announcements");
    assert_eq!(
        database.id_for_key(Keyed::Macro, old_key).expect("looks"),
        None
    );
}

#[test]
fn another_library_has_none_of_this_ones_keys() {
    let here = Database::open_in_memory().expect("opens");
    let there = Database::open_in_memory().expect("opens");
    add_macro(&here, "Walk-in");
    add_macro(&there, "Walk-in");
    here.add_timer(&model::Timer::default()).expect("adds");
    there.add_timer(&model::Timer::default()).expect("adds");
    for kind in [Keyed::Macro, Keyed::Timer] {
        let key = here.keyed(kind).expect("lists")[0].key;
        assert_eq!(
            there.id_for_key(kind, key).expect("looks"),
            None,
            "{kind:?}"
        );
    }
}
