use super::*;

#[test]
fn the_bar_shows_the_first_download_and_describes_every_one() {
    assert_eq!(bar(std::iter::empty()), None);
    let both = [(0.25, "Bible".to_owned()), (0.75, web_remote_details(0.75))];
    let (progress, details) = bar(both.into_iter()).expect("a bar");
    assert_eq!(progress, 0.25);
    assert!(details.starts_with("Bible"));
    assert!(details.contains("75%"));
}
