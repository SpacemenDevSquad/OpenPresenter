use super::ListedTimer;
use macros::timers::counting::State;
use std::time::{Duration, SystemTime};

#[test]
fn a_timer_is_done_until_it_has_time_again() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let mut listed = ListedTimer::new(
        1,
        model::Timer {
            name: "Doors".into(),
            counts: model::TimerCount::Length { seconds: 60 },
            keep_counting: true,
        },
    );
    listed.ended = true;
    // Counting on past zero: still done.
    listed.set_state(State::Held(-5_000), now);
    assert!(listed.ended);
    listed.set_state(State::Held(0), now);
    assert!(listed.ended);
    // Time put back (added, or reset): no longer done.
    listed.set_state(State::Held(30_000), now);
    assert!(!listed.ended);
    listed.ended = true;
    listed.set_state(State::Reset, now);
    assert!(!listed.ended);
}
