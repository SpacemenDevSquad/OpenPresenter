use crate::app::transition::Transition;
use std::time::{Duration, Instant};

#[test]
fn transition_progress() {
    let start = Instant::now();
    let transition = Transition {
        started: start,
        duration: Duration::from_millis(400),
    };
    let deck = transition.duration;
    assert_eq!(transition.amount_over(start, deck), 0.0);
    assert!((transition.amount_over(start + Duration::from_millis(100), deck) - 0.25).abs() < 1e-6);
    assert_eq!(
        transition.amount_over(start + Duration::from_secs(1), deck),
        1.0
    );
    // A screen's own, longer fade is still under way.
    let screen = Duration::from_secs(2);
    assert!((transition.amount_over(start + Duration::from_secs(1), screen) - 0.5).abs() < 1e-6);
    assert_eq!(
        transition.amount_over(start, Duration::ZERO),
        1.0,
        "0 is a cut"
    );
}
