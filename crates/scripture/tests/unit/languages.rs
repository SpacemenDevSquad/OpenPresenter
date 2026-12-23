use crate::languages::{Language, language_first};

#[test]
fn a_system_locale_matches_two_and_three_letter_codes() {
    let english = Language::from_tag("en_US.UTF-8");
    for tag in ["en", "eng", "en-GB", "EN"] {
        assert!(english.matches(tag), "{tag}");
    }
    for tag in ["spa", "es", "", "enm"] {
        assert!(!english.matches(tag), "{tag}");
    }
    let chinese = Language::from_tag("zh-Hans-CN");
    assert!(chinese.matches("cmn"), "Mandarin is Chinese");
    assert!(chinese.matches("zho"));
    // Three letters in, two letters matched.
    assert!(Language::from_tag("deu").matches("de"));
    // A language missing from the table still matches itself.
    assert!(Language::from_tag("haw-US").matches("haw"));
}

#[test]
fn no_known_language_matches_nothing() {
    let unknown = Language::from_tag("");
    assert!(!unknown.matches(""));
    assert!(!unknown.matches("en"));
}

#[test]
fn the_computer_s_language_comes_first_in_the_same_order() {
    let mut tags = ["en", "es", "fr", "spa", "de"];
    language_first(&mut tags, &Language::from_tag("es-MX"), |tag| tag);
    assert_eq!(tags, ["es", "spa", "en", "fr", "de"]);
}
