use crate::controller::macros::timers::times::{parse_length, time_text, until_time};
use chrono::TimeZone;

#[test]
fn times_show_minutes_and_seconds_or_hours() {
    assert_eq!(time_text(309_000), "5:09");
    assert_eq!(time_text(308_001), "5:09", "rounded up");
    assert_eq!(time_text(3_909_000), "1:05:09");
    assert_eq!(time_text(0), "0:00");
    assert_eq!(time_text(-400), "0:00", "less than a second over");
    assert_eq!(time_text(-5_000), "-0:05");
    assert_eq!(time_text(-3_725_000), "-1:02:05");
}

#[test]
fn lengths_read_as_hours_minutes_and_seconds() {
    assert_eq!(parse_length("1:00:00"), Some(3_600_000));
    assert_eq!(parse_length("5:30"), Some(330_000));
    assert_eq!(parse_length("10"), Some(600_000), "minutes");
    assert_eq!(parse_length(" -1:00 "), Some(-60_000));
    assert_eq!(parse_length("1.5"), Some(90_000));
    assert_eq!(parse_length("soon"), None);
    assert_eq!(parse_length("1:2:3:4"), None);
}

#[test]
fn times_of_day_count_to_today_or_tomorrow() {
    let zone = chrono::FixedOffset::east_opt(0).expect("zone");
    let ten = zone.with_ymd_and_hms(2026, 11, 29, 10, 0, 0).unwrap();
    let hour = 3_600_000;
    assert_eq!(until_time("11:00 AM", ten), Some(hour));
    assert_eq!(until_time("11am", ten), Some(hour));
    assert_eq!(until_time("11:30", ten), Some(hour * 3 / 2));
    assert_eq!(until_time("1 PM", ten), Some(hour * 3));
    assert_eq!(
        until_time("12:00 AM", ten),
        Some(hour * 14),
        "midnight: tomorrow's"
    );
    // Passed a little while ago: today's (overtime), not tomorrow's.
    assert_eq!(until_time("9:45 AM", ten), Some(-hour / 4));
    assert_eq!(until_time("13:00 PM", ten), None);
    assert_eq!(until_time("noonish", ten), None);
}
