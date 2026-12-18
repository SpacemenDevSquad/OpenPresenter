use super::*;

#[test]
fn one_jump_at_a_time_and_only_the_newest_waits() {
    let now = Instant::now();
    let mut seeking = Seeking::default();
    assert_eq!(seeking.target(), None);
    assert_eq!(seeking.request(1000, now), Some(1000));
    assert_eq!(seeking.target(), Some(1000));
    // Dragging on: these wait, and only the last is kept.
    assert_eq!(seeking.request(2000, now), None);
    assert_eq!(seeking.request(3000, now), None);
    assert_eq!(seeking.target(), Some(3000));
    assert_eq!(seeking.finished(now), Some(3000));
    assert_eq!(seeking.finished(now), None);
    assert_eq!(seeking.target(), None);
}

#[test]
fn a_jump_that_never_finishes_is_given_up_on() {
    let now = Instant::now();
    let mut seeking = Seeking::default();
    seeking.request(1000, now);
    assert_eq!(seeking.request(2000, now + STUCK_AFTER), Some(2000));
}

#[test]
fn a_jump_that_could_not_start_lets_the_next_go() {
    let now = Instant::now();
    let mut seeking = Seeking::default();
    seeking.request(1000, now);
    seeking.failed();
    assert_eq!(seeking.request(2000, now), Some(2000));
}
