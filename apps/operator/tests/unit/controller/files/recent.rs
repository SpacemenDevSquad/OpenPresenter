use crate::controller::files::recent::{MAX_RECENT, join_recent, parse_recent, with_first};
use std::path::Path;

#[test]
fn the_newest_comes_first_once_and_ten_are_kept() {
    let mut list = Vec::new();
    for number in 0..12 {
        list = with_first(list, Path::new(&format!("/p/{number}.opp")));
    }
    assert_eq!(list.len(), MAX_RECENT);
    assert_eq!(list[0], Path::new("/p/11.opp"));
    let list = with_first(list, Path::new("/p/5.opp"));
    assert_eq!(list[0], Path::new("/p/5.opp"));
    assert_eq!(
        list.iter()
            .filter(|path| *path == Path::new("/p/5.opp"))
            .count(),
        1
    );
    assert_eq!(parse_recent(&join_recent(&list)), list, "round trip");
    assert!(parse_recent("").is_empty());
}
