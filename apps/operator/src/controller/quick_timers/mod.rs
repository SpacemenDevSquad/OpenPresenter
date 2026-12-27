//! The Show tab's Timers (the quick menu's third list): timers kept in the
//! library, each counting down a length or to a time of day, started,
//! stopped and reset from the list. The + under the list adds one in a
//! small window ([`dialog`]).
//!
//! The list is read from the library the first time it is shown. Every
//! timer starts reset. Timers count by the computer's clock; while one
//! runs, a ticker looks four times a second and shows the times again when
//! the shown seconds change. Nothing runs while no timer counts.
//!
//! Macro blocks start, stop, reset and add time to these same timers, ask
//! whether one is done or running, start stacks when one ends, and show
//! one through classes (ADR-0014, [`crate::controller::macros::timers`]).
//! Text boxes can show one too (ADR-0010): what every timer shows is sent
//! to the output engine whenever it changes.

mod dialog;

use crate::controller::Controller;
use crate::controller::mirroring::wire::QuickAction;
use crate::ui::{QuickTimers, TimerEntry};
use database::TimerId;
use macros::timers::counting::{self, State};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::time::{Duration, SystemTime};

/// How often the ticker looks while a timer runs.
const TICK: Duration = Duration::from_millis(250);

/// One timer in the list.
pub(crate) struct ListedTimer {
    pub(crate) id: TimerId,
    pub(crate) timer: model::Timer,
    pub(crate) state: State,
    /// It reached zero and hasn't had time put back since (by Reset,
    /// Start or added time): "timer T is done" (ADR-0014).
    pub(crate) ended: bool,
}

impl ListedTimer {
    /// A timer as the library keeps it, reset.
    pub(crate) fn new(id: TimerId, timer: model::Timer) -> Self {
        Self {
            id,
            timer,
            state: State::Reset,
            ended: false,
        }
    }

    /// Gives it state `state` at `now`: once it has time left again, it is
    /// no longer done.
    pub(crate) fn set_state(&mut self, state: State, now: SystemTime) {
        self.state = state;
        let left = counting::left(&self.timer, state, now);
        self.ended = self.ended && left.is_some_and(|left| left <= 0);
    }
}

/// The timers, and what the window shows of them.
#[derive(Default)]
pub(crate) struct QuickTimersState {
    /// `None` until the list is first shown.
    pub(crate) list: Option<Vec<ListedTimer>>,
    /// The times last shown, to show them again only when they change.
    pub(crate) shown: Vec<String>,
    /// The timers' texts last sent to the output engine, for text boxes
    /// showing a timer (ADR-0010); `None` until sent on this connection.
    pub(crate) sent: Option<Vec<protocol::TimerText>>,
    ticker: slint::Timer,
    /// The timer the pop-out window edits (`None`: a new one).
    editing: Option<TimerId>,
}

impl Controller {
    /// The Timers list came into view: the first time, the timers are read.
    pub fn timers_opened(&mut self) {
        // A mirror shows its master's (ADR-0024).
        if self.is_mirror() {
            return;
        }
        self.listed_timers();
        self.show_timers(true);
    }

    /// The timers, read from the library the first time they are needed.
    pub(crate) fn listed_timers(&mut self) -> &mut Vec<ListedTimer> {
        if self.quick_timers.list.is_none() {
            let timers = self
                .database()
                .map(|database| database.timers())
                .transpose()
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "couldn't read the timers");
                    None
                })
                .unwrap_or_default();
            self.quick_timers.list = Some(
                timers
                    .into_iter()
                    .map(|(id, timer)| ListedTimer::new(id, timer))
                    .collect(),
            );
        }
        self.quick_timers.list.get_or_insert_with(Vec::new)
    }

    /// Start or Stop on timer `index`.
    pub fn timers_start_stop(&mut self, index: usize) {
        if self.quick_on_master(|menu| {
            let timer = menu.timers.get(index)?;
            Some(QuickAction::SetTimer {
                id: timer.id,
                running: !timer.running,
            })
        }) {
            return;
        }
        let now = SystemTime::now();
        if let Some(listed) = self.listed_timer(index) {
            let state = counting::start_or_stop(&listed.timer, listed.state, now);
            listed.set_state(state, now);
        }
        self.show_timers(true);
    }

    /// Reset on timer `index`.
    pub fn timers_reset(&mut self, index: usize) {
        if self.quick_on_master(|menu| Some(QuickAction::ResetTimer(menu.timers.get(index)?.id))) {
            return;
        }
        if let Some(listed) = self.listed_timer(index) {
            listed.set_state(State::Reset, SystemTime::now());
        }
        self.show_timers(true);
    }

    fn listed_timer(&mut self, index: usize) -> Option<&mut ListedTimer> {
        self.quick_timers.list.as_mut()?.get_mut(index)
    }

    /// Shows the list: every row if `rows_changed`, else only the times
    /// that changed. Starts the ticker while a timer runs, and stops it
    /// when none does. Timers that reached zero end, and start their
    /// "When timer ends" stacks; text boxes showing timers get their new
    /// time (ADR-0014).
    pub(crate) fn show_timers(&mut self, rows_changed: bool) {
        // A mirror shows its master's timers, and its own wait till
        // mirroring ends (ADR-0024).
        if self.is_mirror() {
            self.quick_timers.ticker.stop();
            return;
        }
        let now = SystemTime::now();
        let Some(list) = self.quick_timers.list.as_mut() else {
            return;
        };
        let mut ended = Vec::new();
        for listed in list.iter_mut() {
            let running = matches!(listed.state, State::Running(_));
            let left = counting::left(&listed.timer, listed.state, now);
            if running && !listed.ended && left.is_some_and(|left| left <= 0) {
                listed.ended = true;
                ended.push(listed.id);
            }
            listed.state = counting::settle(&listed.timer, listed.state, now);
        }
        let times: Vec<String> = list
            .iter()
            .map(|listed| counting::shown_time(&listed.timer, listed.state, now))
            .collect();
        // For text boxes showing a timer (ADR-0010).
        let texts: Vec<protocol::TimerText> = list
            .iter()
            .zip(&times)
            .map(|(listed, time)| protocol::TimerText {
                timer: listed.id,
                text: time.clone(),
                overtime: counting::left(&listed.timer, listed.state, now)
                    .is_some_and(|left| left < 0),
            })
            .collect();
        let running = list
            .iter()
            .any(|listed| matches!(listed.state, State::Running(_)));
        if rows_changed || times != self.quick_timers.shown {
            let entries: Vec<TimerEntry> = list
                .iter()
                .zip(&times)
                .map(|(listed, time)| TimerEntry {
                    name: listed.timer.name.as_str().into(),
                    time: time.as_str().into(),
                    running: matches!(listed.state, State::Running(_)),
                })
                .collect();
            if let Some(ui) = self.ui.upgrade() {
                ui.global::<QuickTimers>()
                    .set_entries(ModelRc::new(VecModel::from(entries)));
            }
            self.quick_timers.shown = times;
        }
        let ticker = &self.quick_timers.ticker;
        if running && !ticker.running() {
            ticker.start(slint::TimerMode::Repeated, TICK, || {
                crate::controller::with_controller(|controller| controller.show_timers(false));
            });
        } else if !running {
            ticker.stop();
        }
        if self.quick_timers.sent.as_ref() != Some(&texts) {
            self.link.send(protocol::Command::SetTimerTexts {
                timers: texts.clone(),
            });
            self.quick_timers.sent = Some(texts);
        }
        self.show_class_timers(now);
        self.send_controls();
        for timer in ended {
            tracing::info!(timer, "a timer ended");
            self.start_when_timer_ends(timer);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/quick_timers.rs"]
mod tests;
