use crate::controller::editor::typing::presses::{Press, slide_distance};
use std::time::{Duration, Instant};

#[test]
fn clicks_count_up_when_close_in_time_and_place() {
    let start = Instant::now();
    let later = |milliseconds| start + Duration::from_millis(milliseconds);
    let first = Press::new(start, 100.0, 100.0, 1, false);
    assert_eq!(first.next_click(later(200), 100.0, 100.0, 10.0), 2);
    assert_eq!(
        first.next_click(later(200), 109.0, 92.0, 10.0),
        2,
        "moved a bit"
    );
    assert_eq!(
        first.next_click(later(200), 111.0, 100.0, 10.0),
        1,
        "elsewhere"
    );
    assert_eq!(
        first.next_click(later(600), 100.0, 100.0, 10.0),
        1,
        "too late"
    );

    let second = Press::new(start, 100.0, 100.0, 2, false);
    assert_eq!(second.next_click(later(200), 100.0, 100.0, 10.0), 3);
    let third = Press::new(start, 100.0, 100.0, 3, false);
    assert_eq!(
        third.next_click(later(200), 100.0, 100.0, 10.0),
        1,
        "starts over"
    );

    let mut dragged = first.clone();
    dragged.dragged = true;
    assert_eq!(
        dragged.next_click(later(200), 100.0, 100.0, 10.0),
        1,
        "was a drag"
    );
    let mut shifted = first;
    shifted.extend = true;
    assert_eq!(shifted.next_click(later(200), 100.0, 100.0, 10.0), 1);
}

/// The bug behind having to click again and again: on a Retina screen
/// (two pixels to a point) the distance was half what was meant.
#[test]
fn the_click_distance_is_the_same_on_a_retina_screen() {
    let normal = slide_distance(10.0, 1920, 960, 1.0);
    let retina = slide_distance(10.0, 1920, 1920, 2.0);
    assert_eq!(normal, 20.0);
    assert_eq!(normal, retina);
}
