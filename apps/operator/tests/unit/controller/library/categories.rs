use super::existing_category;

#[test]
fn a_category_that_exists_is_found_whatever_its_capitals() {
    let names = ["Hymns", "Christmas"];
    assert_eq!(existing_category(names, "Hymns"), Some("Hymns"));
    assert_eq!(existing_category(names, " christmas "), Some("Christmas"));
    assert_eq!(existing_category(names, "Easter"), None);
}
