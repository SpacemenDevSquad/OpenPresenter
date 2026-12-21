//! Timers in macros (ADR-0014): blocks act on the library's timers, the
//! ones the Show tab's Timers list shows
//! ([`crate::controller::quick_timers`]), and screens' text boxes can show
//! one as it counts.
//!
//! The Timers list's ticker (running only while a timer counts) notices
//! timers reaching zero, which starts every macro's "When timer T ends"
//! stacks, and calls [`Controller::show_class_timers`], which sends a
//! class's text to the output engine whenever its shown time changes
//! (once a second).

pub(crate) mod times;

use super::super::Controller;
use crate::controller::macros::runner;
use crate::controller::macros::runner::actions::TimerDoes;
use crate::controller::macros::timers::times::parse_length;
use crate::controller::quick_timers::counting::{self, State};
use model::TextValue;
use protocol::Command;
use std::collections::HashMap;
use std::time::SystemTime;

/// The classes whose text boxes show a timer: what each shows, and the
/// text last sent.
#[derive(Default)]
pub(crate) struct Timers {
    shown: HashMap<String, (TextValue, String)>,
}

impl Controller {
    /// A timer block ran on the library's timer `timer` (a deleted timer:
    /// nothing happens).
    pub(crate) fn timer_action(&mut self, timer: i64, does: TimerDoes) {
        let now = SystemTime::now();
        let Some(listed) = self
            .listed_timers()
            .iter_mut()
            .find(|listed| listed.id == timer)
        else {
            tracing::warn!(timer, "a macro's timer isn't there");
            return;
        };
        let running = matches!(listed.state, State::Running(_));
        let state = match does {
            TimerDoes::Start if running => return,
            TimerDoes::Stop if !running => return,
            TimerDoes::Start | TimerDoes::Stop => {
                counting::start_or_stop(&listed.timer, listed.state, now)
            }
            TimerDoes::Reset => State::Reset,
            TimerDoes::Add(time) => {
                let Some(more) = parse_length(&time) else {
                    tracing::warn!(time, "a timer's added time can't be read");
                    return;
                };
                counting::add(&listed.timer, listed.state, more)
            }
        };
        listed.set_state(state, now);
        self.show_timers(true);
    }

    /// "set class C text boxes to …" ran: plain text is sent at once; one
    /// showing a timer is kept up to date.
    pub(crate) fn set_class_text(&mut self, class: String, text: TextValue) {
        let shows_timer = shows_timer(&text);
        if shows_timer {
            self.listed_timers();
        }
        let shown = self.shown_text(&text, SystemTime::now());
        if shows_timer {
            self.macros
                .timers
                .shown
                .insert(class.clone(), (text, shown.clone()));
        } else {
            self.macros.timers.shown.remove(&class);
        }
        self.link.send(Command::SetClassText { class, text: shown });
    }

    /// What the library's timers say for conditions (ADR-0014): each
    /// timer's (done, running). Before the timers are read, none has
    /// started, so none is either.
    pub(crate) fn timer_facts(&self) -> HashMap<i64, (bool, bool)> {
        self.quick_timers
            .list
            .iter()
            .flatten()
            .map(|listed| {
                let running = matches!(listed.state, State::Running(_));
                (listed.id, (listed.ended, running))
            })
            .collect()
    }

    /// Classes showing timers get their text again where what they show
    /// changed.
    pub(crate) fn show_class_timers(&mut self, now: SystemTime) {
        let shown: Vec<(String, TextValue)> = self
            .macros
            .timers
            .shown
            .iter()
            .map(|(class, (text, _))| (class.clone(), text.clone()))
            .collect();
        for (class, text) in shown {
            let now_shows = self.shown_text(&text, now);
            if let Some((_, last)) = self.macros.timers.shown.get_mut(&class)
                && *last != now_shows
            {
                last.clone_from(&now_shows);
                self.link.send(Command::SetClassText {
                    class,
                    text: now_shows,
                });
            }
        }
    }

    /// What `text` shows now: a timer as the Timers list shows it (a
    /// deleted or unchosen one as nothing).
    fn shown_text(&self, text: &TextValue, now: SystemTime) -> String {
        match text {
            TextValue::Text(text) => text.clone(),
            // Filled in when the block ran (ADR-0014).
            TextValue::Variable { .. } => String::new(),
            TextValue::Timer { timer } => self
                .quick_timers
                .list
                .iter()
                .flatten()
                .find(|listed| Some(listed.id) == *timer)
                .map(|listed| counting::shown_time(&listed.timer, listed.state, now))
                .unwrap_or_default(),
            TextValue::Join { join } => format!(
                "{}{}",
                self.shown_text(&join.0, now),
                self.shown_text(&join.1, now)
            ),
        }
    }

    /// The library's timer `timer` ended: every macro's "When timer ends"
    /// stacks for it run.
    pub(crate) fn start_when_timer_ends(&mut self, timer: i64) {
        let macros = self
            .database()
            .map(|database| database.macros())
            .transpose()
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read the macros");
                None
            })
            .unwrap_or_default();
        for (macro_id, found) in macros {
            let stacks = runner::runnable_when_ended(&found.stacks, timer);
            if !stacks.is_empty() {
                self.start_stacks(macro_id, stacks, false, None);
            }
        }
    }
}

/// Whether `text` shows a timer.
fn shows_timer(text: &TextValue) -> bool {
    match text {
        TextValue::Text(_) | TextValue::Variable { .. } => false,
        TextValue::Timer { .. } => true,
        TextValue::Join { join } => shows_timer(&join.0) || shows_timer(&join.1),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/timers.rs"]
mod tests;
