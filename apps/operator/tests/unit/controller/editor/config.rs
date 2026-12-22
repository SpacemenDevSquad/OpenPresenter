use super::zone_matches;

fn names() -> Vec<slint::SharedString> {
    [
        "Computer (Europe/Paris)",
        "America/New_York",
        "America/Chicago",
        "Asia/Tokyo",
    ]
    .into_iter()
    .map(Into::into)
    .collect()
}

#[test]
fn an_empty_search_finds_every_zone() {
    assert_eq!(zone_matches(&names(), ""), [0, 1, 2, 3]);
}

#[test]
fn a_search_finds_zones_by_any_case_and_spaces_for_underscores() {
    assert_eq!(zone_matches(&names(), "new york"), [1]);
    assert_eq!(zone_matches(&names(), "AMERICA"), [1, 2]);
    assert_eq!(zone_matches(&names(), "paris"), [0], "the computer's too");
    assert!(zone_matches(&names(), "mars").is_empty());
}
