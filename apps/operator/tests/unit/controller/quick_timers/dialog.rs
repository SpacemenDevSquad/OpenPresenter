use super::{Form, form_of, name_taken, read_form};
use model::{Timer, TimerCount};

fn form(kind: i32, length: &str, clock: &str, pm: bool) -> Form {
    Form {
        name: " Sermon ".into(),
        kind,
        length: length.into(),
        clock: clock.into(),
        pm,
        keep_counting: true,
    }
}

#[test]
fn a_length_is_read_in_minutes_and_seconds() {
    assert_eq!(
        read_form(&form(0, "25:30", "", false)),
        Ok(Timer {
            name: "Sermon".into(),
            counts: TimerCount::Length { seconds: 1530 },
            keep_counting: true,
        })
    );
    assert_eq!(
        read_form(&form(0, "10", "", false)).map(|timer| timer.counts),
        Ok(TimerCount::Length { seconds: 600 })
    );
    assert!(read_form(&form(0, "soon", "", false)).is_err());
    assert!(read_form(&form(0, "0:00", "", false)).is_err());
}

#[test]
fn a_time_of_day_is_read_with_am_or_pm() {
    let read = |clock: &str, pm: bool| read_form(&form(1, "", clock, pm)).map(|timer| timer.counts);
    assert_eq!(
        read("10:30", false),
        Ok(TimerCount::UntilTime {
            hour: 10,
            minute: 30
        })
    );
    assert_eq!(
        read("12:15", false),
        Ok(TimerCount::UntilTime {
            hour: 0,
            minute: 15
        })
    );
    assert_eq!(
        read("12", true),
        Ok(TimerCount::UntilTime {
            hour: 12,
            minute: 0
        })
    );
    assert_eq!(
        read("6:05", true),
        Ok(TimerCount::UntilTime {
            hour: 18,
            minute: 5
        })
    );
    assert!(read("13:00", false).is_err());
    assert!(read("10:75", false).is_err());
}

#[test]
fn a_timer_needs_a_name() {
    let mut nameless = form(0, "5:00", "", false);
    nameless.name = "  ".into();
    assert!(read_form(&nameless).is_err());
}

#[test]
fn a_timer_opens_in_the_form_as_it_was_made() {
    for counts in [
        TimerCount::Length { seconds: 3725 },
        TimerCount::UntilTime { hour: 0, minute: 5 },
        TimerCount::UntilTime {
            hour: 18,
            minute: 45,
        },
    ] {
        let timer = Timer {
            name: "Walk-in".into(),
            counts,
            keep_counting: false,
        };
        assert_eq!(read_form(&form_of(&timer)), Ok(timer));
    }
}

#[test]
fn a_name_another_timer_has_is_taken_whatever_its_capitals() {
    let others = ["Sermon", "Walk-in"];
    assert!(name_taken("Sermon", others));
    assert!(name_taken(" sermon ", others));
    assert!(!name_taken("Sermon 2", others));
    assert!(!name_taken("Sermon", []));
}
