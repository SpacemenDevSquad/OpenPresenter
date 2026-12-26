use super::*;

#[test]
fn every_filter_extension_is_listed_once_in_order() {
    let dialog = FileDialog::new()
        .add_filter("Songs", &["pro", "txt"])
        .add_filter("Text", &["TXT", "md"]);
    assert_eq!(dialog.all_extensions(), ["pro", "txt", "md"]);
}

#[test]
fn no_filter_means_no_extensions() {
    assert!(FileDialog::new().all_extensions().is_empty());
}
