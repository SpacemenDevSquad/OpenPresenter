use super::options::{last_backup, shown_date};
use super::{MAX_KEEP, SCHEDULES, Schedule, clamp_keep, time_left};
use chrono::{NaiveDate, NaiveDateTime};
use std::time::Duration;

fn at(hour: u32, minute: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 17)
        .and_then(|day| day.and_hms_opt(hour, minute, 0))
        .expect("a time")
}

#[test]
fn backups_are_off_until_turned_on() {
    // What is used when nothing was chosen.
    assert_eq!(SCHEDULES[0].2, Schedule::Off);
}

#[test]
fn the_next_backup_waits_for_the_newest_to_be_old_enough() {
    let hour = Duration::from_secs(3600);
    assert_eq!(time_left(None, at(9, 0), hour), None, "there is none yet");
    let left = time_left(Some(at(9, 0)), at(9, 20), hour);
    assert_eq!(left, Some(Duration::from_secs(40 * 60)));
    assert_eq!(time_left(Some(at(9, 0)), at(10, 0), hour), None);
    assert_eq!(time_left(Some(at(9, 0)), at(15, 0), hour), None);
    let clock_set_back = time_left(Some(at(15, 0)), at(9, 0), hour);
    assert_eq!(clock_set_back, None);
}

#[test]
fn at_least_one_backup_is_kept() {
    assert_eq!(clamp_keep(0), 1);
    assert_eq!(clamp_keep(10), 10);
    assert_eq!(clamp_keep(5000), MAX_KEEP);
}

#[test]
fn dates_are_easy_to_read() {
    assert_eq!(shown_date(at(14, 5)), "December 17, 2026, 2:05 PM");
}

#[test]
fn a_backup_with_nothing_new_to_save_says_so() {
    let newest = Some(at(14, 5));
    let date = "December 17, 2026, 2:05 PM";
    assert_eq!(last_backup(newest, false), format!("Last backup: {date}"));
    assert_eq!(
        last_backup(newest, true),
        format!("No changes since the last backup: {date}")
    );
    assert_eq!(last_backup(None, false), "No backups yet");
}
