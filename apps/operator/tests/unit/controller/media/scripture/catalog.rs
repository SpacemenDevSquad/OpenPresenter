use crate::controller::media::scripture::catalog::{listing_detail, matching};

fn words(item: &(&str, &str, &str)) -> String {
    format!("{} {} {}", item.0, item.1, item.2)
}

#[test]
fn every_word_searched_must_match_ignoring_capitals() {
    let catalog = [
        ("Berean Standard Bible", "BSB", "English"),
        ("King James Version", "KJV", "English"),
        ("Reina Valera Gómez", "RVG", "Spanish"),
    ];
    assert_eq!(matching(&catalog, "", words), [0, 1, 2]);
    assert_eq!(matching(&catalog, "kjv", words), [1]);
    assert_eq!(matching(&catalog, "english bible", words), [0]);
    assert_eq!(matching(&catalog, "  SPANISH  ", words), [2]);
    assert_eq!(matching(&catalog, "gómez", words), [2]);
    assert!(matching(&catalog, "klingon", words).is_empty());
}

#[test]
fn a_row_names_the_language_and_abbreviation() {
    assert_eq!(listing_detail("English", "BSB"), "English · BSB");
    assert_eq!(listing_detail("Welsh", ""), "Welsh");
    assert_eq!(listing_detail("", "TSV"), "TSV");
}
