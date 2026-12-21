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
//! These are separate from the timers that macro blocks make (ADR-0014).

pub(crate) mod counting;
mod dialog;

use crate::controller::Controller;
use crate::ui::{QuickTimers, TimerEntry};
use counting::State;
use database::TimerId;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::time::{Duration, SystemTime};

/// How often the ticker looks while a timer runs.
const TICK: Duration = Duration::from_millis(250);

/// One timer in the list.
pub(crate) struct ListedTimer {
    id: TimerId,
    timer: model::Timer,
    state: State,
}

/// The timers, and what the window shows of them.
#[derive(Default)]
pub(crate) struct QuickTimersState {
    /// `None` until the list is first shown.
    list: Option<Vec<ListedTimer>>,
    /// The times last shown, to show them again only when they change.
    shown: Vec<String>,
    ticker: slint::Timer,
    /// The timer the pop-out window edits (`None`: a new one).
    editing: Option<TimerId>,
}

impl Controller {
    /// The Timers list came into view: the first time, the timers are read.
    pub fn timers_opened(&mut self) {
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
                    .map(|(id, timer)| ListedTimer {
                        id,
                        timer,
                        state: State::Reset,
                    })
                    .collect(),
            );
        }
        self.show_timers(true);
    }

    /// Start or Stop on timer `index`.
    pub fn timers_start_stop(&mut self, index: usize) {
        let now = SystemTime::now();
        if let Some(listed) = self.listed_timer(index) {
            listed.state = counting::start_or_stop(&listed.timer, listed.state, now);
        }
        self.show_timers(true);
    }

    /// Reset on timer `index`.
    pub fn timers_reset(&mut self, index: usize) {
        if let Some(listed) = self.listed_timer(index) {
            listed.state = State::Reset;
        }
        self.show_timers(true);
    }

    fn listed_timer(&mut self, index: usize) -> Option<&mut ListedTimer> {
        self.quick_timers.list.as_mut()?.get_mut(index)
    }

    /// Shows the list: every row if `rows_changed`, else only the times
    /// that changed. Starts the ticker while a timer runs, and stops it
    /// when none does.
    fn show_timers(&mut self, rows_changed: bool) {
        let now = SystemTime::now();
        let Some(list) = self.quick_timers.list.as_mut() else {
            return;
        };
        for listed in list.iter_mut() {
            listed.state = counting::settle(&listed.timer, listed.state, now);
        }
        let times: Vec<String> = list
            .iter()
            .map(|listed| counting::shown_time(&listed.timer, listed.state, now))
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
    }
}
