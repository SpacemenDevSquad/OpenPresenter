use super::*;

#[test]
fn host_names_read_as_people_write_them() {
    assert_eq!(tidy("Peters-MacBook-Pro.local\n"), "Peters MacBook Pro");
    assert_eq!(tidy("SOUND-BOOTH"), "SOUND BOOTH");
}

#[test]
fn there_is_always_a_name() {
    assert!(!computer_name().trim().is_empty());
}
