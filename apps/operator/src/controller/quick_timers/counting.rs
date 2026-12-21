//! How a quick menu timer counts, by the computer's clock.

use crate::controller::macros::timers::times::{add_millis, time_text, until_time};
use model::{Timer, TimerCount};
use std::time::SystemTime;

/// Where a timer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    /// Not started since it was made, reset or edited.
    Reset,
    /// Counting: zero is at this moment.
    Running(SystemTime),
    /// Stopped with this many milliseconds left (negative: overtime).
    Held(i64),
}

/// The state after Start (or Stop, if it is running) at `now`. A length
/// goes on from where it stopped; a time of day always counts to that
/// time, since the clock didn't stop.
pub(crate) fn start_or_stop(timer: &Timer, state: State, now: SystemTime) -> State {
    match (state, timer.counts) {
        (State::Running(_), _) => State::Held(left(timer, state, now).unwrap_or(0)),
        (State::Reset, TimerCount::Length { seconds }) => {
            State::Running(add_millis(now, i64::from(seconds) * 1000))
        }
        (State::Held(held), TimerCount::Length { .. }) => State::Running(add_millis(now, held)),
        (_, TimerCount::UntilTime { hour, minute }) => {
            match until_time(&format!("{hour}:{minute:02}"), chrono::Local::now()) {
                Some(millis) => State::Running(add_millis(now, millis)),
                None => state,
            }
        }
    }
}

/// The state after `more` milliseconds are added (taken off, if
/// negative) (ADR-0014). A reset length is held at its full time
/// plus `more`; a reset time of day has nothing to add to.
pub(crate) fn add(timer: &Timer, state: State, more: i64) -> State {
    match (state, timer.counts) {
        (State::Reset, TimerCount::Length { seconds }) => {
            State::Held(i64::from(seconds) * 1000 + more)
        }
        (State::Reset, TimerCount::UntilTime { .. }) => state,
        (State::Held(held), _) => State::Held(held + more),
        (State::Running(end), _) => State::Running(add_millis(end, more)),
    }
}

/// Milliseconds left at `now` (negative: overtime). `None` for a time of
/// day that hasn't started: it shows the time instead.
pub(crate) fn left(timer: &Timer, state: State, now: SystemTime) -> Option<i64> {
    match (state, timer.counts) {
        (State::Reset, TimerCount::Length { seconds }) => Some(i64::from(seconds) * 1000),
        (State::Reset, TimerCount::UntilTime { .. }) => None,
        (State::Held(held), _) => Some(held),
        (State::Running(end), _) => Some(match end.duration_since(now) {
            Ok(left) => left.as_millis() as i64,
            Err(past) => -(past.duration().as_millis() as i64),
        }),
    }
}

/// A running timer that reached zero and doesn't keep counting stops
/// there. Returns the state to keep.
pub(crate) fn settle(timer: &Timer, state: State, now: SystemTime) -> State {
    match state {
        State::Running(_) if !timer.keep_counting && left(timer, state, now) <= Some(0) => {
            State::Held(0)
        }
        _ => state,
    }
}

/// What the list shows: the time left, or "10:30 AM" for a time of day
/// that hasn't started.
pub(crate) fn shown_time(timer: &Timer, state: State, now: SystemTime) -> String {
    match left(timer, state, now) {
        Some(millis) => time_text(millis),
        None => match timer.counts {
            TimerCount::UntilTime { hour, minute } => clock_text(hour, minute),
            TimerCount::Length { seconds } => time_text(i64::from(seconds) * 1000),
        },
    }
}

/// A time of day as "10:30 AM".
pub(crate) fn clock_text(hour: u8, minute: u8) -> String {
    let half = if hour < 12 { "AM" } else { "PM" };
    let shown = match hour % 12 {
        0 => 12,
        other => other,
    };
    format!("{shown}:{minute:02} {half}")
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/quick_timers/counting.rs"]
mod tests;
