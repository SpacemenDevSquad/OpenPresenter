use crate::controller::library::files::file_name_safe;

#[test]
fn deck_titles_become_safe_file_names() {
    assert_eq!(file_name_safe("Amazing Grace"), "Amazing Grace");
    assert_eq!(
        file_name_safe("Psalm 90 / Satisfy: Us?"),
        "Psalm 90 - Satisfy- Us-"
    );
    assert_eq!(file_name_safe("  "), "Deck");
}
