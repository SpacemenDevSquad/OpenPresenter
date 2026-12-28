//! Running macros.

use crate::controller::Controller;
use database::MacroId;
use macros::runner;
use macros::runner::Runner;
use macros::runner::actions::Action;
use macros::runner::variables::Variables;
use slint::ComponentHandle;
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
    /// Its variables (ADR-0014), blank when it starts.
    variables: Variables,
    /// Its stacks started by "When (variable) changes": each one's place
    /// among the macro's stacks, and among `stacks`.
    started_by_change: Vec<(usize, usize)>,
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
        // On a mirror, the master's (ADR-0024).
        if self.quick_on_master(|menu| {
            let entry = menu.macros.get(index)?;
            Some(crate::controller::mirroring::wire::QuickAction::RunMacro(
                entry.id,
            ))
        }) {
            return;
        }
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
        self.run_from_button(id);
    }

    /// Run was clicked under the canvas: the macro open there runs, as if
    /// its pinned button had been clicked.
    pub fn macros_run_selected(&mut self) {
        if let Some(id) = self.macros.selected {
            self.run_from_button(id);
        }
    }

    /// Runs macro `id` for a button (pinned, or Run), unless a run started
    /// by a button is still going.
    pub(crate) fn run_from_button(&mut self, id: MacroId) {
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
        let started = self.start_stacks(id, runner::runnable(&found.stacks), from_pin, notify);
        if started
            && self.macros.selected == Some(id)
            && let Some(ui) = self.ui.upgrade()
        {
            let macros = ui.global::<crate::ui::Macros>();
            macros.set_run_serial(macros.get_run_serial().wrapping_add(1));
        }
        started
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
            variables: Variables::default(),
            started_by_change: Vec::new(),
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
            // What conditions are checked against, as things are now.
            let facts = self.condition_facts();
            let Some(running) = self
                .macros
                .running
                .iter_mut()
                .find(|found| found.run == run)
            else {
                return;
            };
            let Running {
                stacks, variables, ..
            } = running;
            let Some((Some(runner), timer)) = stacks.get_mut(stack) else {
                return;
            };
            let Some(action) = runner.next_action(variables, &|condition, variables| {
                facts.holds(condition, variables)
            }) else {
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
                Action::Changed(name) => self.start_when_changed(run, &name),
                other => self.perform(other),
            }
        }
    }

    /// Variable `name` of run `run` changed (ADR-0014): the macro's stacks
    /// under "When (it) changes" start, in the same run, except one still
    /// running from before (so stacks that set each other's variables
    /// can't go round forever).
    fn start_when_changed(&mut self, run: u64, name: &str) {
        let Some(macro_id) = self
            .macros
            .running
            .iter()
            .find(|found| found.run == run)
            .map(|found| found.macro_id)
        else {
            return;
        };
        let Some(found) = self.read_macro(macro_id) else {
            return;
        };
        for (place, blocks) in runner::runnable_when_changed(&found.stacks, name) {
            let Some(running) = self
                .macros
                .running
                .iter_mut()
                .find(|found| found.run == run)
            else {
                return;
            };
            let earlier = running
                .started_by_change
                .iter()
                .find(|(started, _)| *started == place)
                .map(|(_, stack)| *stack);
            let stack = match earlier {
                Some(stack) if running.stacks[stack].0.is_some() => continue,
                Some(stack) => {
                    running.stacks[stack].0 = Some(Runner::new(blocks));
                    stack
                }
                None => {
                    running
                        .stacks
                        .push((Some(Runner::new(blocks)), slint::Timer::default()));
                    let stack = running.stacks.len() - 1;
                    running.started_by_change.push((place, stack));
                    stack
                }
            };
            self.continue_macro(run, stack);
        }
    }

    /// What "if" blocks' conditions are checked against (ADR-0014).
    fn condition_facts(&self) -> runner::conditions::Facts {
        runner::conditions::Facts {
            timers: self.timer_facts(),
            props: self.props_on_screen.clone(),
            displays: self
                .added_outputs()
                .into_iter()
                .map(|display| display.label)
                .collect(),
            screens: self
                .database()
                .and_then(|database| database.display_screens().ok())
                .unwrap_or_default(),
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
