//! Timers in macros (ADR-0014): each macro's timers, counting down for a
//! length or to a time of day, and the screens' text boxes showing them.
//!
//! A timer belongs to its macro and is known by its name there. It counts
//! by the computer's clock, so it stays right however often it is looked
//! at. While any timer counts, or a class's text boxes show one, a ticker
//! runs four times a second: it notices timers reaching zero (a timer
//! without "keep going" stops at 0:00; "When timer T ends" stacks start),
//! and sends a class's text to the output engine whenever its shown time
//! changes (once a second). Nothing runs while no timer counts.

use super::super::Controller;
use super::run::{self, TimerDoes};
use database::MacroId;
use model::TextValue;
use protocol::Command;
use std::collections::HashMap;
use std::time::{Duration, SystemTime};

/// How often the ticker looks, while a timer counts.
const TICK: Duration = Duration::from_millis(250);

/// One timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Timer {
    state: State,
    /// Counts on past zero, as overtime.
    keep_going: bool,
    /// It reached zero since it was last started ("timer T is done").
    ended: bool,
    /// What it was started at, in milliseconds: what "stop" goes back to.
    start: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Counting: zero is at this moment.
    Running(SystemTime),
    /// Paused (or stopped, or done) with this many milliseconds left
    /// (negative: overtime).
    Held(i64),
}

impl Timer {
    /// Milliseconds left at `now` (negative: overtime).
    fn left(&self, now: SystemTime) -> i64 {
        match self.state {
            State::Running(end) => match end.duration_since(now) {
                Ok(left) => left.as_millis() as i64,
                Err(past) => -(past.duration().as_millis() as i64),
            },
            State::Held(left) => left,
        }
    }

    fn running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }
}

/// The macros' timers, and the classes showing them.
#[derive(Default)]
pub(in crate::controller) struct Timers {
    timers: HashMap<(MacroId, String), Timer>,
    /// Each class showing a timer: its macro, what it shows, and the text
    /// last sent.
    shown: HashMap<String, (MacroId, TextValue, String)>,
    ticker: slint::Timer,
}

impl Controller {
    /// A timer block ran in macro `macro_id`.
    pub(super) fn timer_action(&mut self, macro_id: MacroId, name: String, does: TimerDoes) {
        let now = SystemTime::now();
        let key = (macro_id, name);
        let current = self.macros.timers.timers.get(&key).copied();
        let timer = match does {
            TimerDoes::CountDown {
                time,
                until,
                keep_going,
            } => {
                let length = if until {
                    until_time(&time, chrono::Local::now())
                } else {
                    parse_length(&time)
                };
                let Some(length) = length else {
                    tracing::warn!(time, "a timer's time can't be read");
                    return;
                };
                Timer {
                    state: State::Running(add_millis(now, length)),
                    keep_going,
                    ended: false,
                    start: length,
                }
            }
            TimerDoes::Stop => {
                let Some(timer) = current else { return };
                Timer {
                    state: State::Held(timer.start),
                    ended: false,
                    ..timer
                }
            }
            TimerDoes::Pause => {
                let Some(timer) = current.filter(Timer::running) else {
                    return;
                };
                Timer {
                    state: State::Held(timer.left(now)),
                    ..timer
                }
            }
            TimerDoes::Resume => {
                let Some(timer) = current.filter(|timer| !timer.running()) else {
                    return;
                };
                let left = timer.left(now);
                // A timer at zero (not going on past it) has nothing left.
                if left <= 0 && !timer.keep_going {
                    return;
                }
                Timer {
                    state: State::Running(add_millis(now, left)),
                    ..timer
                }
            }
            TimerDoes::Add(time) => {
                let (Some(timer), Some(more)) = (current, parse_length(&time)) else {
                    return;
                };
                let left = timer.left(now) + more;
                let state = match timer.state {
                    State::Running(_) => State::Running(add_millis(now, left)),
                    State::Held(_) => State::Held(left),
                };
                Timer {
                    state,
                    // Time added after zero: it can end again.
                    ended: timer.ended && left <= 0,
                    ..timer
                }
            }
        };
        self.macros.timers.timers.insert(key, timer);
        self.tick_timers();
    }

    /// "set class C text boxes to …" ran in macro `macro_id`: plain text
    /// is sent at once; one showing a timer is kept up to date.
    pub(super) fn set_class_text(&mut self, macro_id: MacroId, class: String, text: TextValue) {
        let shown = self.shown_text(macro_id, &text, SystemTime::now());
        if shows_timer(&text) {
            self.macros
                .timers
                .shown
                .insert(class.clone(), (macro_id, text, shown.clone()));
        } else {
            self.macros.timers.shown.remove(&class);
        }
        self.link.send(Command::SetClassText { class, text: shown });
        self.tick_timers();
    }

    /// What macro `macro_id`'s timers say for `condition`s (ADR-0014):
    /// each timer's (done, running).
    pub(super) fn timer_facts(&self, macro_id: MacroId) -> HashMap<String, (bool, bool)> {
        self.macros
            .timers
            .timers
            .iter()
            .filter(|((owner, _), _)| *owner == macro_id)
            .map(|((_, name), timer)| (name.clone(), (timer.ended, timer.running())))
            .collect()
    }

    /// The ticker: timers reaching zero end (and start their "When timer
    /// ends" stacks), and classes showing timers get their new text. It
    /// keeps running only while a timer counts.
    fn tick_timers(&mut self) {
        let now = SystemTime::now();
        let mut ended = Vec::new();
        for (key, timer) in &mut self.macros.timers.timers {
            if timer.running() && !timer.ended && timer.left(now) <= 0 {
                timer.ended = true;
                if !timer.keep_going {
                    timer.state = State::Held(0);
                }
                ended.push(key.clone());
            }
        }
        // Text boxes showing timers: sent when what they show changes.
        let shown: Vec<(String, MacroId, TextValue)> = self
            .macros
            .timers
            .shown
            .iter()
            .map(|(class, (macro_id, text, _))| (class.clone(), *macro_id, text.clone()))
            .collect();
        for (class, macro_id, text) in shown {
            let now_shows = self.shown_text(macro_id, &text, now);
            if let Some((_, _, last)) = self.macros.timers.shown.get_mut(&class)
                && *last != now_shows
            {
                last.clone_from(&now_shows);
                self.link.send(Command::SetClassText {
                    class,
                    text: now_shows,
                });
            }
        }
        let counting = self.macros.timers.timers.values().any(Timer::running);
        let ticker = &self.macros.timers.ticker;
        if counting && !ticker.running() {
            ticker.start(slint::TimerMode::Repeated, TICK, || {
                crate::with_controller(Controller::tick_timers);
            });
        } else if !counting {
            ticker.stop();
        }
        for (macro_id, name) in ended {
            tracing::info!(macro_id, timer = name, "a timer ended");
            self.start_when_ended(macro_id, &name);
        }
    }

    /// What `text` shows now, in macro `macro_id`: a timer as its time
    /// (0:00 for one never started).
    fn shown_text(&self, macro_id: MacroId, text: &TextValue, now: SystemTime) -> String {
        match text {
            TextValue::Text(text) => text.clone(),
            TextValue::Timer { timer } => {
                let left = self
                    .macros
                    .timers
                    .timers
                    .get(&(macro_id, timer.clone()))
                    .map_or(0, |timer| timer.left(now));
                time_text(left)
            }
            TextValue::Join { join } => format!(
                "{}{}",
                self.shown_text(macro_id, &join.0, now),
                self.shown_text(macro_id, &join.1, now)
            ),
        }
    }

    /// Timer `name` of macro `macro_id` ended: its "When timer ends"
    /// stacks run.
    fn start_when_ended(&mut self, macro_id: MacroId, name: &str) {
        let Some(found) = self.read_macro(macro_id) else {
            return;
        };
        let stacks = run::runnable_when_ended(&found.stacks, name);
        if !stacks.is_empty() {
            self.start_stacks(macro_id, stacks, false, None);
        }
    }

    /// A macro was deleted: its timers go, and stop showing.
    pub(super) fn forget_timers(&mut self, macro_id: MacroId) {
        self.macros
            .timers
            .timers
            .retain(|(owner, _), _| *owner != macro_id);
        self.macros
            .timers
            .shown
            .retain(|_, (owner, _, _)| *owner != macro_id);
    }
}

/// Whether `text` shows a timer.
fn shows_timer(text: &TextValue) -> bool {
    match text {
        TextValue::Text(_) => false,
        TextValue::Timer { .. } => true,
        TextValue::Join { join } => shows_timer(&join.0) || shows_timer(&join.1),
    }
}

/// `time` plus `millis` (which may be negative).
fn add_millis(time: SystemTime, millis: i64) -> SystemTime {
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
pub(super) fn time_text(millis: i64) -> String {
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
pub(super) fn parse_length(text: &str) -> Option<i64> {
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
pub(super) fn until_time<Tz: chrono::TimeZone>(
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
mod tests {
    use super::*;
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

    #[test]
    fn joined_text_and_timers_show_one_after_the_other() {
        let text = TextValue::Join {
            join: Box::new((
                TextValue::Text("Starts in ".into()),
                TextValue::Timer {
                    timer: "service".into(),
                },
            )),
        };
        assert!(shows_timer(&text));
        assert!(!shows_timer(&TextValue::Text("Welcome".into())));
    }
}
