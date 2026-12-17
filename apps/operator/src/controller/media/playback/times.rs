//! Reading and writing times.

/// `ms` as a time with hundredths: `1:23.45`, or `1:02:03.45` from an
/// hour.
pub(crate) fn format_time(ms: u64) -> String {
    let hundredths = (ms + 5) / 10;
    let (hours, minutes) = (hundredths / 360_000, hundredths / 6_000 % 60);
    let (seconds, rest) = (hundredths / 100 % 60, hundredths % 100);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}.{rest:02}")
    } else {
        format!("{minutes}:{seconds:02}.{rest:02}")
    }
}

/// A typed time, in milliseconds: `83.4`, `1:23.45` or `1:02:03.45`.
pub(crate) fn parse_time(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let (whole, last) = parts.split_at(parts.len() - 1);
    let seconds: f64 = last[0].trim().parse().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    let mut total = 0u64;
    for part in whole {
        total = total * 60 + part.trim().parse::<u64>().ok()?;
    }
    Some(total * 60_000 + (seconds * 1000.0).round() as u64)
}
