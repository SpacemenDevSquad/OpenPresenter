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

pub(crate) mod times;

use super::super::Controller;
use crate::controller::macros::runner;
use crate::controller::macros::runner::actions::TimerDoes;
use crate::controller::macros::timers::times::{add_millis, parse_length, time_text, until_time};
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
pub(crate) struct Timers {
    timers: HashMap<(MacroId, String), Timer>,
    /// Each class showing a timer: its macro, what it shows, and the text
    /// last sent.
    shown: HashMap<String, (MacroId, TextValue, String)>,
    ticker: slint::Timer,
}

impl Controller {
    /// A timer block ran in macro `macro_id`.
    pub(crate) fn timer_action(&mut self, macro_id: MacroId, name: String, does: TimerDoes) {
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
    pub(crate) fn set_class_text(&mut self, macro_id: MacroId, class: String, text: TextValue) {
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
    pub(crate) fn timer_facts(&self, macro_id: MacroId) -> HashMap<String, (bool, bool)> {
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
                crate::controller::with_controller(Controller::tick_timers);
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
        let stacks = runner::runnable_when_ended(&found.stacks, name);
        if !stacks.is_empty() {
            self.start_stacks(macro_id, stacks, false, None);
        }
    }

    /// A macro was deleted: its timers go, and stop showing.
    pub(crate) fn forget_timers(&mut self, macro_id: MacroId) {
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

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/timers.rs"]
mod tests;
