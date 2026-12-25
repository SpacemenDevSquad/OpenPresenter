use super::{State, add, clock_text, left, settle, shown_time, start_or_stop};
use model::{Timer, TimerCount};
use std::time::{Duration, SystemTime};

fn five_minutes(keep_counting: bool) -> Timer {
    Timer {
        name: "Sermon".into(),
        counts: TimerCount::Length { seconds: 300 },
        keep_counting,
    }
}

#[test]
fn a_length_counts_down_stops_and_goes_on() {
    let timer = five_minutes(false);
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    assert_eq!(shown_time(&timer, State::Reset, start), "5:00");
    let running = start_or_stop(&timer, State::Reset, start);
    let later = start + Duration::from_secs(61);
    assert_eq!(shown_time(&timer, running, later), "3:59");
    let stopped = start_or_stop(&timer, running, later);
    assert_eq!(stopped, State::Held(239_000));
    // Time passing while stopped doesn't count.
    let resumed = start_or_stop(&timer, stopped, later + Duration::from_secs(600));
    assert_eq!(
        left(&timer, resumed, later + Duration::from_secs(600)),
        Some(239_000)
    );
}

#[test]
fn at_zero_a_timer_stops_unless_it_keeps_counting() {
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let past_zero = start + Duration::from_secs(312);
    let stops = five_minutes(false);
    let running = start_or_stop(&stops, State::Reset, start);
    assert_eq!(settle(&stops, running, past_zero), State::Held(0));
    assert_eq!(shown_time(&stops, State::Held(0), past_zero), "0:00");

    let keeps = five_minutes(true);
    let running = start_or_stop(&keeps, State::Reset, start);
    assert_eq!(settle(&keeps, running, past_zero), running);
    assert_eq!(shown_time(&keeps, running, past_zero), "-0:12");
}

#[test]
fn a_time_of_day_shows_the_time_until_started() {
    let timer = Timer {
        name: "Walk-in".into(),
        counts: TimerCount::UntilTime {
            hour: 22,
            minute: 5,
        },
        keep_counting: false,
    };
    assert_eq!(
        shown_time(&timer, State::Reset, SystemTime::now()),
        "10:05 PM"
    );
    assert!(matches!(
        start_or_stop(&timer, State::Reset, SystemTime::now()),
        State::Running(_)
    ));
}

#[test]
fn clock_times_use_am_and_pm() {
    assert_eq!(clock_text(0, 0), "12:00 AM");
    assert_eq!(clock_text(9, 5), "9:05 AM");
    assert_eq!(clock_text(12, 30), "12:30 PM");
    assert_eq!(clock_text(23, 59), "11:59 PM");
}

#[test]
fn added_time_goes_onto_what_is_left() {
    let timer = five_minutes(false);
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    // Reset: held at the full time plus what was added.
    assert_eq!(add(&timer, State::Reset, 60_000), State::Held(360_000));
    assert_eq!(
        add(&timer, State::Held(10_000), -20_000),
        State::Held(-10_000)
    );
    let running = start_or_stop(&timer, State::Reset, start);
    let added = add(&timer, running, 60_000);
    assert_eq!(left(&timer, added, start), Some(360_000));
    // A time of day that hasn't started has nothing to add to.
    let until = Timer {
        counts: TimerCount::UntilTime {
            hour: 10,
            minute: 30,
        },
        ..five_minutes(false)
    };
    assert_eq!(add(&until, State::Reset, 60_000), State::Reset);
}
