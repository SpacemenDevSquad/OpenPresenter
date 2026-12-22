use super::add_class;

#[test]
fn a_class_is_added_once_without_spaces_at_its_ends() {
    let mut classes = Vec::new();
    assert!(add_class(&mut classes, "  lower third "));
    assert!(!add_class(&mut classes, "lower third"), "already there");
    assert!(!add_class(&mut classes, "   "), "blank");
    assert!(
        add_class(&mut classes, "Lower Third"),
        "case counts, as in macros"
    );
    assert_eq!(classes, ["lower third", "Lower Third"]);
}
