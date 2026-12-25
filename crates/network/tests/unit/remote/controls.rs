use super::*;
use std::time::Duration;

fn prop(id: i64, on: bool) -> PropButton {
    PropButton {
        id,
        name: format!("Prop {id}"),
        on,
    }
}

fn picture(number: u64) -> Picture {
    Picture {
        number,
        jpeg: "/9j/".into(),
    }
}

fn kinds(replies: &[Reply]) -> Vec<String> {
    replies
        .iter()
        .map(|reply| {
            serde_json::to_value(reply).expect("writes")["type"]
                .as_str()
                .expect("a type")
                .to_owned()
        })
        .collect()
}

#[test]
fn everything_goes_first_then_only_what_changed() {
    let now = SystemTime::now();
    let mut state = ControlState::default();
    state.controls.props = vec![prop(1, false)];
    let mut sent = Sent::default();
    assert_eq!(
        kinds(&sent.replies(&state, now)),
        ["slides", "live", "macros", "props", "timers"]
    );
    assert!(sent.replies(&state, now).is_empty(), "nothing changed");

    state.controls.props = vec![prop(1, true)];
    state.controls.slides.next = true;
    assert_eq!(kinds(&sent.replies(&state, now)), ["slides", "props"]);
    // Going live is the one message a service sends at every slide.
    state.controls.live.slide = Some(0);
    assert_eq!(kinds(&sent.replies(&state, now)), ["live"]);
}

#[test]
fn each_picture_goes_once_and_again_only_when_redrawn() {
    let now = SystemTime::now();
    let mut state = ControlState::default();
    state.controls.props = vec![prop(1, false), prop(2, false)];
    state.pictures.insert(1, picture(0));
    // One for a prop that isn't listed is never sent.
    state.pictures.insert(9, picture(1));
    let mut sent = Sent::default();
    let first = sent.replies(&state, now);
    assert_eq!(
        kinds(&first),
        ["slides", "live", "macros", "props", "picture", "timers"]
    );
    assert!(sent.replies(&state, now).is_empty());

    state.pictures.insert(2, picture(2));
    state.pictures.insert(1, picture(3));
    let pictures: Vec<i64> = sent
        .replies(&state, now)
        .iter()
        .map(|reply| match reply {
            Reply::Picture { prop, .. } => *prop,
            other => panic!("only pictures, not {other:?}"),
        })
        .collect();
    assert_eq!(pictures, [1, 2]);
}

#[test]
fn a_running_timer_is_sent_once_with_the_time_left_then() {
    let now = SystemTime::now();
    let row = |time| TimerRow {
        id: 4,
        name: "Countdown".into(),
        time,
        keeps_counting: true,
    };
    let mut state = ControlState::default();
    state.controls.timers = vec![
        row(TimerTime::Running(now + Duration::from_millis(90_500))),
        row(TimerTime::Running(now - Duration::from_secs(5))),
        row(TimerTime::Held(30_000)),
        row(TimerTime::Until("10:30 AM".into())),
    ];
    let mut sent = Sent::default();
    let replies = sent.replies(&state, now);
    let Some(Reply::Timers { timers }) = replies.last() else {
        panic!("timers last");
    };
    let shown: Vec<(bool, Option<i64>, Option<&str>)> = timers
        .iter()
        .map(|timer| (timer.running, timer.left, timer.until.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            (true, Some(90_500), None),
            (true, Some(-5_000), None),
            (false, Some(30_000), None),
            (false, None, Some("10:30 AM")),
        ]
    );
    // Counting on changes nothing that is sent: the device counts.
    let later = now + Duration::from_secs(3);
    assert!(sent.replies(&state, later).is_empty());
}
