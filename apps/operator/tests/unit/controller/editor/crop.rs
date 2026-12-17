use crate::controller::editor::crop::{pan, parse_percent, percent_text};
use model::Crop;

#[test]
fn panning_moves_the_crop_but_never_past_the_picture() {
    let crop = Crop {
        left: 1000,
        right: 3000,
        top: 0,
        bottom: 2000,
    };
    // 100 px of a 1000-px picture to the right: 10% more off the left.
    let moved = pan(crop, 100, 0, 1000.0, 1000.0);
    assert_eq!((moved.left, moved.right), (2000, 2000));
    // Far to the left: stops at the picture's left edge.
    let moved = pan(crop, -5000, 0, 1000.0, 1000.0);
    assert_eq!((moved.left, moved.right), (0, 4000));
    // Up past the top: nothing to move into.
    let moved = pan(crop, 0, -50, 1000.0, 1000.0);
    assert_eq!((moved.top, moved.bottom), (0, 2000));
    // Down: the bottom gives what the top takes.
    let moved = pan(crop, 0, 500, 1000.0, 1000.0);
    assert_eq!((moved.top, moved.bottom), (2000, 0));
}

#[test]
fn crop_fields_read_and_show_percent() {
    assert_eq!(percent_text(1000), "10");
    assert_eq!(percent_text(1250), "12.5");
    assert_eq!(percent_text(0), "0");
    assert_eq!(parse_percent("12.5"), Some(1250));
    assert_eq!(parse_percent(" 10 % "), Some(1000));
    assert_eq!(parse_percent("101"), None);
    assert_eq!(parse_percent("-1"), None);
    assert_eq!(parse_percent("abc"), None);
}
