use crate::Database;

#[test]
fn devices_pair_are_renamed_seen_and_forgotten() {
    let database = Database::open_in_memory().expect("opens");
    let phone = database
        .add_remote_device("iPhone", "key-one", 100)
        .expect("adds");
    let tablet = database
        .add_remote_device("Tablet", "key-two", 200)
        .expect("adds");
    assert!(
        database
            .rename_remote_device(phone, "Pastor's phone")
            .expect("renames")
    );
    database.saw_remote_device(tablet, 300).expect("notes");
    let devices = database.remote_devices().expect("reads");
    let names: Vec<&str> = devices.iter().map(|device| device.name.as_str()).collect();
    assert_eq!(names, ["Pastor's phone", "Tablet"]);
    assert_eq!(devices[1].last_seen, Some(300));
    assert_eq!(
        database.remote_device_with_key("key-two").expect("finds"),
        Some(tablet)
    );

    assert!(database.remove_remote_device(phone).expect("removes"));
    assert!(!database.remove_remote_device(phone).expect("already gone"));
    assert_eq!(
        database.remote_device_with_key("key-one").expect("finds"),
        None
    );
    assert!(
        !database
            .rename_remote_device(phone, "x")
            .expect("nothing to rename")
    );
}

#[test]
fn a_key_pairs_one_device_only() {
    let database = Database::open_in_memory().expect("opens");
    database.add_remote_device("A", "same", 1).expect("adds");
    assert!(database.add_remote_device("B", "same", 2).is_err());
}
