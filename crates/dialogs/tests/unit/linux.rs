use super::*;

#[test]
fn a_file_uri_becomes_its_path_with_escapes_undone() {
    assert_eq!(
        path_of_file_uri("file:///home/pat/Sunday%20Service.opp"),
        Some(PathBuf::from("/home/pat/Sunday Service.opp"))
    );
    assert_eq!(
        path_of_file_uri("file:///home/pat/Lob%C3%A9.opp"),
        Some(PathBuf::from("/home/pat/Lobé.opp"))
    );
}

#[test]
fn a_host_before_the_path_is_skipped() {
    assert_eq!(
        path_of_file_uri("file://localhost/tmp/a.opp"),
        Some(PathBuf::from("/tmp/a.opp"))
    );
}

#[test]
fn a_stray_percent_is_kept() {
    assert_eq!(
        path_of_file_uri("file:///tmp/100%.opp"),
        Some(PathBuf::from("/tmp/100%.opp"))
    );
}

#[test]
fn anything_but_a_local_file_is_no_path() {
    assert_eq!(path_of_file_uri("https://example.com/a.opp"), None);
}

#[test]
fn the_extension_is_added_only_when_left_out() {
    assert_eq!(
        with_extension(PathBuf::from("/tmp/Easter"), Some("opp")),
        PathBuf::from("/tmp/Easter.opp")
    );
    assert_eq!(
        with_extension(PathBuf::from("/tmp/Easter.txt"), Some("opp")),
        PathBuf::from("/tmp/Easter.txt")
    );
    assert_eq!(
        with_extension(PathBuf::from("/tmp/Easter"), None),
        PathBuf::from("/tmp/Easter")
    );
}
