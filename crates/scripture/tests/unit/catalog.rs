use crate::catalog::parse_catalog;

#[test]
fn translations_are_listed_by_name_and_odd_names_left_out() {
    let listings =
        parse_catalog(include_bytes!("../fixtures/available_translations.json")).expect("reads");
    let ids: Vec<&str> = listings.iter().map(|listing| listing.id.as_str()).collect();
    assert_eq!(ids, ["AAB", "BSB", "spa_tst"]);
    assert_eq!(listings[2].language_name, "Spanish");
    assert_eq!(listings[2].language, "spa");
    assert_eq!(listings[1].verses, 31086);
    assert!(parse_catalog(b"[]").is_err());
}
