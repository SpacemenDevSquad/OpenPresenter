//! Running a macro (ADR-0014), with no UI or timers: a [`Runner`] steps
//! through one stack of blocks and hands out what to do next, one action
//! at a time. The controller carries the actions out, and waits where a
//! "Wait" block says to before asking for the next.

pub(crate) mod actions;
pub(crate) mod conditions;
pub(crate) mod variables;

use crate::controller::macros::runner::actions::{Action, TimerDoes, VolumeOf};
use crate::controller::macros::runner::variables::Variables;
use model::Block;
use std::time::Duration;

/// A list of blocks being run: the blocks, the next one, and how many
/// more times the list runs after this time ("repeat").
#[derive(Debug)]
struct Frame {
    blocks: Vec<Block>,
    next: usize,
    again: u32,
}

/// One stack of a macro, being run.
#[derive(Debug)]
pub(crate) struct Runner {
    frames: Vec<Frame>,
}

impl Runner {
    /// Runs `blocks` (a stack, its "When this macro runs" block included).
    pub(crate) fn new(blocks: Vec<Block>) -> Self {
        Self {
            frames: vec![Frame {
                blocks,
                next: 0,
                again: 0,
            }],
        }
    }

    /// What to do next, or `None` when the stack is done. `holds` says
    /// whether an "if"'s condition holds now (ADR-0014); `variables` are
    /// the run's, which "set" blocks change and places take values from.
    pub(crate) fn next_action(
        &mut self,
        variables: &mut Variables,
        holds: &dyn Fn(&model::Condition, &Variables) -> bool,
    ) -> Option<Action> {
        loop {
            let frame = self.frames.last_mut()?;
            let Some(block) = frame.blocks.get(frame.next).cloned() else {
                if frame.again > 0 {
                    frame.again -= 1;
                    frame.next = 0;
                } else {
                    self.frames.pop();
                }
                continue;
            };
            frame.next += 1;
            let count = |input: &model::Input<u32>| variables.whole(input, 1.0, MOST_COUNT);
            let percent = |input: &model::Input<u32>| variables.whole(input, 1.0, 100);
            let action = match &block {
                // Variables, timers and "is" blocks only matter inside
                // other blocks; hats do nothing when run.
                Block::WhenMacroRuns
                | Block::WhenTimerEnds { .. }
                | Block::WhenVariableChanges { .. }
                | Block::Timer { .. }
                | Block::Join { .. }
                | Block::TimerCheck(_)
                | Block::Variable(_)
                | Block::Named { .. }
                | Block::Compare(_) => continue,
                Block::SetVariable { name, value } => {
                    if variables.set(name, value) {
                        Action::Changed(name.clone())
                    } else {
                        continue;
                    }
                }
                Block::StartTimer { timer }
                | Block::StopTimer { timer }
                | Block::ResetTimer { timer }
                | Block::AddTime { timer, .. } => {
                    // A timer block with no timer chosen does nothing.
                    let Some(timer) = variables.timer(timer) else {
                        continue;
                    };
                    let does = match &block {
                        Block::StartTimer { .. } => TimerDoes::Start,
                        Block::StopTimer { .. } => TimerDoes::Stop,
                        Block::AddTime { time, .. } => TimerDoes::Add(variables.plain(time)),
                        _ => TimerDoes::Reset,
                    };
                    Action::Timer { timer, does }
                }
                Block::If { condition, body } => {
                    // An empty condition doesn't hold.
                    let held = condition
                        .as_ref()
                        .is_some_and(|condition| holds(condition, variables));
                    if held && !body.is_empty() {
                        self.frames.push(Frame {
                            blocks: body.clone(),
                            next: 0,
                            again: 0,
                        });
                    }
                    continue;
                }
                Block::IfElse {
                    condition,
                    body,
                    else_body,
                } => {
                    let held = condition
                        .as_ref()
                        .is_some_and(|condition| holds(condition, variables));
                    let chosen = if held { body } else { else_body };
                    if !chosen.is_empty() {
                        self.frames.push(Frame {
                            blocks: chosen.clone(),
                            next: 0,
                            again: 0,
                        });
                    }
                    continue;
                }
                Block::Repeat { times, body } => {
                    let times = count(times).unwrap_or(0);
                    if times > 0 && !body.is_empty() {
                        self.frames.push(Frame {
                            blocks: body.clone(),
                            next: 0,
                            again: times - 1,
                        });
                    }
                    continue;
                }
                // A count from a blank variable does nothing.
                Block::Forward { slides } => match count(slides) {
                    Some(slides) => Action::Forward(slides),
                    None => continue,
                },
                Block::Back { slides } => match count(slides) {
                    Some(slides) => Action::Back(slides),
                    None => continue,
                },
                Block::BlackDisplay { display } => Action::Black(Some(variables.display(display))),
                Block::Black => Action::Black(None),
                Block::ClearDisplay { display } => Action::Clear(Some(variables.display(display))),
                Block::Clear => Action::Clear(None),
                Block::EndMacro => Action::End,
                Block::StartMacro { macro_id } => Action::StartMacro {
                    macro_id: *macro_id,
                    wait: false,
                },
                Block::StartMacroAndWait { macro_id } => Action::StartMacro {
                    macro_id: *macro_id,
                    wait: true,
                },
                Block::ShowPropOn { prop, display } => Action::ShowProp {
                    prop: variables.prop(prop),
                    display: Some(variables.display(display)),
                },
                Block::ShowProp { prop } => Action::ShowProp {
                    prop: variables.prop(prop),
                    display: None,
                },
                Block::HidePropFrom { prop, display } => Action::HideProp {
                    prop: variables.prop(prop),
                    display: Some(variables.display(display)),
                },
                Block::HideProp { prop } => Action::HideProp {
                    prop: variables.prop(prop),
                    display: None,
                },
                Block::HideAllProps => Action::HideAllProps,
                Block::ForwardDecks { decks } => match count(decks) {
                    Some(decks) => Action::Decks(i64::from(decks)),
                    None => continue,
                },
                Block::BackDecks { decks } => match count(decks) {
                    Some(decks) => Action::Decks(-i64::from(decks)),
                    None => continue,
                },
                Block::SetScreen { display, screen } => Action::SetScreen {
                    display: variables.display(display),
                    screen: variables.screen(screen),
                },
                Block::SetClassText { class, text } => Action::ClassText {
                    class: variables.plain(class),
                    text: variables.text(text),
                },
                Block::HideClass { class } => Action::ClassHidden {
                    class: variables.plain(class),
                    hidden: true,
                },
                Block::ShowClass { class } => Action::ClassHidden {
                    class: variables.plain(class),
                    hidden: false,
                },
                Block::Wait { tenths } => match variables.whole(tenths, 10.0, MOST_TENTHS) {
                    Some(tenths) => Action::Wait(Duration::from_millis(u64::from(tenths) * 100)),
                    None => continue,
                },
                Block::SetOutputVolume { percent: level }
                | Block::SetMonitorVolume { percent: level }
                | Block::SetSlideVolume { percent: level } => {
                    let Some(level) = percent(level) else {
                        continue;
                    };
                    let which = match &block {
                        Block::SetOutputVolume { .. } => VolumeOf::Output,
                        Block::SetMonitorVolume { .. } => VolumeOf::Monitor,
                        _ => VolumeOf::Slide,
                    };
                    Action::Volume {
                        which,
                        percent: level,
                    }
                }
            };
            return Some(action);
        }
    }
}

/// The most slides, decks or times a variable's number can be.
const MOST_COUNT: u32 = 999;

/// The longest wait a variable's number of seconds can make, in tenths.
const MOST_TENTHS: u32 = 36_000;

/// The stacks of `stacks` that run when a macro runs: those that start
/// with "When this macro runs".
pub(crate) fn runnable(stacks: &[model::BlockStack]) -> Vec<Vec<Block>> {
    started_by(stacks, &Block::WhenMacroRuns)
}

/// The stacks of `stacks` that start when the library's timer `timer`
/// ends: those that start with "When timer `timer` ends" (ADR-0014).
pub(crate) fn runnable_when_ended(stacks: &[model::BlockStack], timer: i64) -> Vec<Vec<Block>> {
    started_by(stacks, &Block::WhenTimerEnds { timer: Some(timer) })
}

/// The stacks of `stacks` that start when variable `name` changes in a
/// run (ADR-0014): their places among the stacks, and their blocks.
pub(crate) fn runnable_when_changed(
    stacks: &[model::BlockStack],
    name: &str,
) -> Vec<(usize, Vec<Block>)> {
    stacks
        .iter()
        .enumerate()
        .filter(|(_, stack)| {
            matches!(stack.blocks.first(),
                Some(Block::WhenVariableChanges { variable: Some(watched) }) if watched == name)
        })
        .map(|(place, stack)| (place, stack.blocks.clone()))
        .collect()
}

fn started_by(stacks: &[model::BlockStack], hat: &Block) -> Vec<Vec<Block>> {
    stacks
        .iter()
        .filter(|stack| stack.blocks.first() == Some(hat))
        .map(|stack| stack.blocks.clone())
        .collect()
}

/// Where "forward / back X decks" goes (ADR-0014): from the deck of live
/// slide `live` (numbered across the playlist), `decks` decks on (back
/// when negative), its first slide that can go live. Dividers and decks
/// with no slide that can go live are skipped; it stops at the first or
/// last deck. `None` if nothing is live or there is nowhere to go.
pub(crate) fn deck_target(items: &[model::Item], live: Option<usize>, decks: i64) -> Option<usize> {
    let live = live?;
    // Each deck that can go live: its first slide that can, numbered
    // across the playlist; and which deck the live slide is in.
    let mut first_slides = Vec::new();
    let mut current = None;
    let mut start = 0;
    for item in items {
        let end = start + item.slides.len();
        if !item.is_divider()
            && let Some(first) = item.slides.iter().position(|slide| !slide.disabled)
        {
            if (start..end).contains(&live) {
                current = Some(first_slides.len());
            }
            first_slides.push(start + first);
        }
        start = end;
    }
    let current = current?;
    let last = first_slides.len().checked_sub(1)?;
    let target = (current as i64 + decks).clamp(0, last as i64) as usize;
    (target != current).then(|| first_slides[target])
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/runner.rs"]
mod tests;
