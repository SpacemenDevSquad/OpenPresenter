use crate::controller::media::scripture::catalog::{listing_detail, matching};

fn listing(id: &str, name: &str, short_name: &str, language: &str) -> scripture::Listing {
    scripture::Listing {
        id: id.into(),
        name: name.into(),
        english_name: name.into(),
        short_name: short_name.into(),
        language_name: language.into(),
        verses: 31_000,
    }
}

#[test]
fn every_word_searched_must_match_ignoring_capitals() {
    let catalog = [
        listing("BSB", "Berean Standard Bible", "BSB", "English"),
        listing("eng_kjv", "King James Version", "KJV", "English"),
        listing("spa_rvg", "Reina Valera Gómez", "RVG", "Spanish"),
    ];
    assert_eq!(matching(&catalog, ""), [0, 1, 2]);
    assert_eq!(matching(&catalog, "kjv"), [1]);
    assert_eq!(matching(&catalog, "english bible"), [0]);
    assert_eq!(matching(&catalog, "  SPANISH  "), [2]);
    assert!(matching(&catalog, "klingon").is_empty());
}

#[test]
fn a_row_names_the_language_and_abbreviation() {
    let bsb = listing("BSB", "Berean Standard Bible", "BSB", "English");
    assert_eq!(listing_detail(&bsb), "English · BSB");
    let unnamed = listing("x", "X", "", "Welsh");
    assert_eq!(listing_detail(&unnamed), "Welsh");
}
