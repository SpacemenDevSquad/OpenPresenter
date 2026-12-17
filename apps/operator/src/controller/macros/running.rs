//! Running macros.

use crate::controller::Controller;
use crate::controller::macros::runner;
use crate::controller::macros::runner::Runner;
use crate::controller::macros::runner::actions::Action;
use database::{DesignKind, MacroId};
use protocol::Command;
use std::time::{Duration, Instant};

/// The shortest time a clicked macro stays lit, so even one that is done
/// at once visibly flashes (and a double click can't run it twice).
const SHORTEST_LIGHT: Duration = Duration::from_millis(400);

/// A running macro: its stacks being run (each with the timer of the
/// "Wait" it is in, if any), and when it started.
pub(crate) struct Running {
    /// Which run (a macro can run more than once at the same time).
    pub(crate) run: u64,
    pub(crate) macro_id: MacroId,
    /// Started from its pinned button (lit, and not started again from
    /// there until done); otherwise by a block.
    pub(crate) from_pin: bool,
    started: Instant,
    pub(crate) stacks: Vec<(Option<Runner>, slint::Timer)>,
    /// Keeps it lit until [`SHORTEST_LIGHT`] has passed, once done.
    linger: slint::Timer,
    /// A run's stack waiting for this one to finish ("start macro X and
    /// wait for finish").
    notify: Option<(u64, usize)>,
}

/// The most macro runs at once: a macro that starts itself stops here
/// rather than forever.
const MOST_RUNS: usize = 32;

impl Controller {
    /// A pinned macro was clicked (its place among the pinned ones): it
    /// runs, unless a run started from its pinned button is still going
    /// (no double runs from a panicked double click). Runs started by
    /// blocks don't count: they are separate.
    pub fn macros_run_pinned(&mut self, index: usize) {
        let Some(id) = self
            .macros
            .list
            .iter()
            .filter(|entry| entry.pinned)
            .nth(index)
            .map(|entry| entry.id)
        else {
            return;
        };
        if self
            .macros
            .running
            .iter()
            .any(|run| run.macro_id == id && run.from_pin)
        {
            return;
        }
        self.start_run(id, true, None);
    }

    /// Starts a run of macro `id` (from its pinned button, or a block);
    /// when it is done, stack `notify` of another run carries on. Returns
    /// whether it started.
    pub(crate) fn start_run(
        &mut self,
        id: MacroId,
        from_pin: bool,
        notify: Option<(u64, usize)>,
    ) -> bool {
        if self.macros.running.len() >= MOST_RUNS {
            tracing::warn!(
                macro_id = id,
                "too many macros running at once; not started"
            );
            return false;
        }
        let Some(found) = self.read_macro(id) else {
            tracing::warn!(macro_id = id, "a macro to start isn't there");
            return false;
        };
        self.start_stacks(id, runner::runnable(&found.stacks), from_pin, notify)
    }

    /// Starts a run of macro `id` running `runners` (its stacks that start
    /// on what happened: "When this macro runs", or "When timer T ends").
    pub(crate) fn start_stacks(
        &mut self,
        id: MacroId,
        runners: Vec<Vec<model::Block>>,
        from_pin: bool,
        notify: Option<(u64, usize)>,
    ) -> bool {
        if self.macros.running.len() >= MOST_RUNS {
            tracing::warn!(
                macro_id = id,
                "too many macros running at once; not started"
            );
            return false;
        }
        self.macros.next_run += 1;
        let run = self.macros.next_run;
        tracing::info!(macro_id = id, stacks = runners.len(), "running a macro");
        self.macros.running.push(Running {
            run,
            macro_id: id,
            from_pin,
            started: Instant::now(),
            stacks: runners
                .into_iter()
                .map(|blocks| (Some(Runner::new(blocks)), slint::Timer::default()))
                .collect(),
            linger: slint::Timer::default(),
            notify,
        });
        self.show_macro_list();
        let count = self
            .macros
            .running
            .last()
            .map_or(0, |found| found.stacks.len());
        for stack in 0..count {
            self.continue_macro(run, stack);
        }
        self.finish_macro_if_done(run);
        true
    }

    /// Carries on running stack `stack` of run `run` until it waits (a
    /// "Wait" block, or a macro it waits for) or is done.
    fn continue_macro(&mut self, run: u64, stack: usize) {
        loop {
            let Some(macro_id) = self
                .macros
                .running
                .iter()
                .find(|found| found.run == run)
                .map(|found| found.macro_id)
            else {
                return;
            };
            // What conditions are checked against, as things are now.
            let facts = self.condition_facts(macro_id);
            let Some(running) = self
                .macros
                .running
                .iter_mut()
                .find(|found| found.run == run)
            else {
                return;
            };
            let Some((Some(runner), timer)) = running.stacks.get_mut(stack) else {
                return;
            };
            let Some(action) = runner.next_action(&|condition| facts.holds(condition)) else {
                running.stacks[stack].0 = None;
                self.finish_macro_if_done(run);
                return;
            };
            match action {
                Action::Wait(duration) => {
                    timer.start(slint::TimerMode::SingleShot, duration, move || {
                        crate::controller::with_controller(|controller| {
                            controller.continue_macro(run, stack)
                        });
                    });
                    return;
                }
                Action::End => {
                    // Every stack of this run stops (and its waits).
                    for (runner, timer) in &mut running.stacks {
                        *runner = None;
                        timer.stop();
                    }
                    self.finish_macro_if_done(run);
                    return;
                }
                Action::StartMacro { macro_id: None, .. } => {
                    tracing::warn!("a start macro block has no macro chosen");
                }
                Action::StartMacro {
                    macro_id: Some(id),
                    wait,
                } => {
                    let notify = wait.then_some((run, stack));
                    // Waiting: this stack carries on when that run is done.
                    if self.start_run(id, false, notify) && wait {
                        return;
                    }
                }
                // Timers belong to their macro (ADR-0014).
                Action::Timer { timer, does } => self.timer_action(macro_id, timer, does),
                Action::ClassText { class, text } if !class.is_empty() => {
                    self.set_class_text(macro_id, class, text);
                }
                other => self.perform(other),
            }
        }
    }

    /// What "if" blocks' conditions are checked against (ADR-0014).
    fn condition_facts(&self, macro_id: MacroId) -> runner::conditions::Facts {
        runner::conditions::Facts {
            timers: self.timer_facts(macro_id),
            props: self.props_on_screen.clone(),
            displays: self
                .displays
                .iter()
                .filter(|display| display.added)
                .map(|display| display.label.clone())
                .collect(),
            screens: self
                .database()
                .and_then(|database| database.display_screens().ok())
                .unwrap_or_default(),
        }
    }

    /// Does what a running macro says.
    fn perform(&mut self, action: Action) {
        match action {
            Action::Forward(slides) => {
                for _ in 0..slides {
                    self.next();
                }
            }
            Action::Back(slides) => {
                for _ in 0..slides {
                    self.previous();
                }
            }
            Action::Black(None) => self.link.send(Command::SetBlack { on: true }),
            Action::Clear(None) => self.link.send(Command::SetBlack { on: false }),
            Action::Black(Some(display)) | Action::Clear(Some(display)) if display.is_empty() => {
                tracing::warn!("a display block has no display chosen");
            }
            Action::Black(Some(display)) => {
                self.link
                    .send(Command::SetDisplayBlack { display, on: true });
            }
            Action::Clear(Some(display)) => {
                self.link
                    .send(Command::SetDisplayBlack { display, on: false });
            }
            Action::ShowProp { prop: None, .. } | Action::HideProp { prop: None, .. } => {
                tracing::warn!("a prop block has no prop chosen");
            }
            Action::ShowProp { display, .. } | Action::HideProp { display, .. }
                if display.as_deref() == Some("") =>
            {
                tracing::warn!("a prop block has no display chosen");
            }
            Action::ShowProp {
                prop: Some(prop),
                display,
            } => {
                let design = self.database().and_then(|database| {
                    database
                        .designs(DesignKind::Prop)
                        .ok()?
                        .into_iter()
                        .find(|(id, _)| *id == prop)
                        .map(|(_, design)| design)
                });
                match design {
                    Some(design) => self.link.send(Command::ShowProp {
                        prop,
                        design: Box::new(design),
                        display,
                    }),
                    None => tracing::warn!(prop, "a prop to show isn't there"),
                }
            }
            Action::HideProp {
                prop: Some(prop),
                display,
            } => self.link.send(Command::HideProp { prop, display }),
            Action::HideAllProps => self.link.send(Command::HideAllProps),
            Action::Decks(decks) => {
                let target = runner::deck_target(&self.presentation.items, self.live.slide, decks);
                if let Some(index) = target {
                    self.follow_live = true;
                    self.link.send(Command::GoToSlide { index });
                }
            }
            Action::SetScreen { display, screen } => match screen {
                _ if display.is_empty() => {
                    tracing::warn!("a screen block has no display chosen");
                }
                None => tracing::warn!("a screen block has no screen chosen"),
                Some(model::ScreenChoice::Default) => self.set_screen_of(&display, None),
                Some(model::ScreenChoice::Screen(screen)) => {
                    self.set_screen_of(&display, Some(screen));
                }
            },
            Action::ClassText { class, .. } | Action::ClassHidden { class, .. }
                if class.is_empty() =>
            {
                tracing::warn!("a class block has no class name");
            }
            // Sent with its macro, for its timers (see `continue_macro`).
            Action::ClassText { .. } | Action::Timer { .. } => {}
            Action::ClassHidden { class, hidden } => {
                self.link.send(Command::SetClassHidden { class, hidden });
            }
            // Volumes (ADR-0014): the two in Settings are kept, as their
            // sliders do; the slide's lasts until another slide goes live.
            Action::Volume { which, percent } => match which {
                runner::actions::VolumeOf::Output => self.set_audio_level(true, percent as i32),
                runner::actions::VolumeOf::Monitor => self.set_audio_level(false, percent as i32),
                runner::actions::VolumeOf::Slide => self.link.send(Command::SetSlideLevel {
                    percent: percent.min(100),
                }),
            },
            Action::Wait(_) | Action::End | Action::StartMacro { .. } => {}
        }
    }

    /// Once every stack of run `run` is done it ends: a run from a pinned
    /// button stays lit until it has been lit long enough to see. A run
    /// that was waited for lets its waiting stack carry on.
    fn finish_macro_if_done(&mut self, run: u64) {
        let Some(running) = self.macros.running.iter().find(|found| found.run == run) else {
            return;
        };
        if running.stacks.iter().any(|(runner, _)| runner.is_some()) {
            return;
        }
        let lit = running.started.elapsed();
        if running.from_pin && lit < SHORTEST_LIGHT {
            running.linger.start(
                slint::TimerMode::SingleShot,
                SHORTEST_LIGHT - lit,
                move || {
                    crate::controller::with_controller(|controller| controller.stop_macro(run));
                },
            );
            return;
        }
        self.stop_macro(run);
    }

    /// Run `run` is done.
    fn stop_macro(&mut self, run: u64) {
        let Some(index) = self
            .macros
            .running
            .iter()
            .position(|found| found.run == run)
        else {
            return;
        };
        let done = self.macros.running.remove(index);
        self.show_macro_list();
        if let Some((waiting, stack)) = done.notify {
            self.continue_macro(waiting, stack);
        }
    }
}
