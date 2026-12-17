//! Reading and writing times.

use std::time::{Duration, SystemTime};

/// `time` plus `millis` (which may be negative).
pub(crate) fn add_millis(time: SystemTime, millis: i64) -> SystemTime {
    let length = Duration::from_millis(millis.unsigned_abs());
    if millis >= 0 {
        time + length
    } else {
        time.checked_sub(length).unwrap_or(time)
    }
}

/// A time left as a timer shows it: whole seconds, rounded up (so it says
/// 0:00 only at zero), as M:SS, or H:MM:SS from an hour up. Overtime shows
/// with a minus sign, counting up from -0:01.
pub(crate) fn time_text(millis: i64) -> String {
    let (sign, seconds) = if millis > 0 {
        ("", (millis + 999) / 1000)
    } else {
        (if millis <= -1000 { "-" } else { "" }, -millis / 1000)
    };
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{sign}{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{sign}{minutes}:{seconds:02}")
    }
}

/// A length as typed, in milliseconds: "1:00:00" (hours, minutes,
/// seconds), "5:30" (minutes and seconds) or "10" (minutes); a leading
/// minus makes it negative (to take time off). `None` if it isn't one.
pub(crate) fn parse_length(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim()),
        None => (false, text),
    };
    let parts: Vec<&str> = text.split(':').map(str::trim).collect();
    let number = |part: &str| {
        part.parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    let seconds = match parts.as_slice() {
        [minutes] => number(minutes)? * 60.0,
        [minutes, seconds] => number(minutes)? * 60.0 + number(seconds)?,
        [hours, minutes, seconds] => {
            number(hours)? * 3600.0 + number(minutes)? * 60.0 + number(seconds)?
        }
        _ => return None,
    };
    let millis = (seconds * 1000.0).round() as i64;
    Some(if negative { -millis } else { millis })
}

/// Milliseconds from `now` to the time of day typed ("11:00 AM", "11am",
/// "23:00", "11:30:15 PM"). A time earlier today counts as today's (zero
/// or overtime: started late) if it was up to an hour ago, else as
/// tomorrow's.
/// `None` if it isn't a time of day.
pub(crate) fn until_time<Tz: chrono::TimeZone>(
    text: &str,
    now: chrono::DateTime<Tz>,
) -> Option<i64> {
    use chrono::{Duration as Span, NaiveTime};
    let compact: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect::<String>()
        .to_uppercase();
    let (clock, half) = if let Some(clock) = compact.strip_suffix("AM") {
        (clock, Some(false))
    } else if let Some(clock) = compact.strip_suffix("PM") {
        (clock, Some(true))
    } else {
        (compact.as_str(), None)
    };
    let parts: Vec<u32> = clock
        .split(':')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let (hour, minute, second) = match parts.as_slice() {
        [hour] => (*hour, 0, 0),
        [hour, minute] => (*hour, *minute, 0),
        [hour, minute, second] => (*hour, *minute, *second),
        _ => return None,
    };
    let hour = match half {
        Some(pm) if (1..=12).contains(&hour) => hour % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None => hour,
    };
    let time = NaiveTime::from_hms_opt(hour, minute, second)?;
    let today = now.date_naive().and_time(time);
    let target = now.timezone().from_local_datetime(&today).earliest()?;
    let mut left = target.signed_duration_since(now.clone());
    if left < -Span::hours(1) {
        left += Span::days(1);
    }
    Some(left.num_milliseconds())
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/timers/times.rs"]
mod tests;
