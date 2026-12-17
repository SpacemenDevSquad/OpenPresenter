use crate::controller::library::plural;

#[test]
fn plurals() {
    assert_eq!(plural(1, "deck"), "1 deck");
    assert_eq!(plural(0, "deck"), "0 decks");
    assert_eq!(plural(2, "category"), "2 categories");
    assert_eq!(plural(1, "category"), "1 category");
    assert_eq!(plural(5, "match"), "5 matches");
}
