//! Running a macro (ADR-0014), with no UI or timers: a [`Runner`] steps
//! through one stack of blocks and hands out what to do next, one action
//! at a time. The controller carries the actions out, and waits where a
//! "Wait" block says to before asking for the next.

pub(crate) mod actions;
pub(crate) mod conditions;

use crate::controller::macros::runner::actions::{Action, TimerDoes, VolumeOf};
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
    /// whether an "if"'s condition holds now (ADR-0014).
    pub(crate) fn next_action(
        &mut self,
        holds: &dyn Fn(&model::Condition) -> bool,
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
            let action = match block {
                // Variables and "is" blocks only matter inside other blocks;
                // hats and "create timer" do nothing when run.
                Block::WhenMacroRuns
                | Block::WhenTimerEnds { .. }
                | Block::CreateTimer { .. }
                | Block::TimerName { .. }
                | Block::Join { .. }
                | Block::TimerCheck(_)
                | Block::Variable(_)
                | Block::Compare(_) => continue,
                // A timer block with no timer dropped in does nothing.
                Block::CountDown { timer: None, .. }
                | Block::StopTimer { timer: None }
                | Block::PauseTimer { timer: None }
                | Block::ResumeTimer { timer: None }
                | Block::AddTime { timer: None, .. } => continue,
                Block::CountDown {
                    timer: Some(timer),
                    time,
                    until,
                    keep_going,
                } => Action::Timer {
                    timer,
                    does: TimerDoes::CountDown {
                        time,
                        until,
                        keep_going,
                    },
                },
                Block::StopTimer { timer: Some(timer) } => Action::Timer {
                    timer,
                    does: TimerDoes::Stop,
                },
                Block::PauseTimer { timer: Some(timer) } => Action::Timer {
                    timer,
                    does: TimerDoes::Pause,
                },
                Block::ResumeTimer { timer: Some(timer) } => Action::Timer {
                    timer,
                    does: TimerDoes::Resume,
                },
                Block::AddTime {
                    time,
                    timer: Some(timer),
                } => Action::Timer {
                    timer,
                    does: TimerDoes::Add(time),
                },
                Block::If { condition, body } => {
                    // An empty condition doesn't hold.
                    if condition.as_ref().is_some_and(holds) && !body.is_empty() {
                        self.frames.push(Frame {
                            blocks: body,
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
                    let chosen = if condition.as_ref().is_some_and(holds) {
                        body
                    } else {
                        else_body
                    };
                    if !chosen.is_empty() {
                        self.frames.push(Frame {
                            blocks: chosen,
                            next: 0,
                            again: 0,
                        });
                    }
                    continue;
                }
                Block::Repeat { times, body } => {
                    if times > 0 && !body.is_empty() {
                        self.frames.push(Frame {
                            blocks: body,
                            next: 0,
                            again: times - 1,
                        });
                    }
                    continue;
                }
                Block::Forward { slides } => Action::Forward(slides),
                Block::Back { slides } => Action::Back(slides),
                Block::BlackDisplay { display } => Action::Black(Some(display)),
                Block::Black => Action::Black(None),
                Block::ClearDisplay { display } => Action::Clear(Some(display)),
                Block::Clear => Action::Clear(None),
                Block::EndMacro => Action::End,
                Block::StartMacro { macro_id } => Action::StartMacro {
                    macro_id,
                    wait: false,
                },
                Block::StartMacroAndWait { macro_id } => Action::StartMacro {
                    macro_id,
                    wait: true,
                },
                Block::ShowPropOn { prop, display } => Action::ShowProp {
                    prop,
                    display: Some(display),
                },
                Block::ShowProp { prop } => Action::ShowProp {
                    prop,
                    display: None,
                },
                Block::HidePropFrom { prop, display } => Action::HideProp {
                    prop,
                    display: Some(display),
                },
                Block::HideProp { prop } => Action::HideProp {
                    prop,
                    display: None,
                },
                Block::HideAllProps => Action::HideAllProps,
                Block::ForwardDecks { decks } => Action::Decks(i64::from(decks)),
                Block::BackDecks { decks } => Action::Decks(-i64::from(decks)),
                Block::SetScreen { display, screen } => Action::SetScreen { display, screen },
                Block::SetClassText { class, text } => Action::ClassText { class, text },
                Block::HideClass { class } => Action::ClassHidden {
                    class,
                    hidden: true,
                },
                Block::ShowClass { class } => Action::ClassHidden {
                    class,
                    hidden: false,
                },
                Block::Wait { tenths } => {
                    Action::Wait(Duration::from_millis(u64::from(tenths) * 100))
                }
                Block::SetOutputVolume { percent } => Action::Volume {
                    which: VolumeOf::Output,
                    percent,
                },
                Block::SetMonitorVolume { percent } => Action::Volume {
                    which: VolumeOf::Monitor,
                    percent,
                },
                Block::SetSlideVolume { percent } => Action::Volume {
                    which: VolumeOf::Slide,
                    percent,
                },
            };
            return Some(action);
        }
    }
}

/// The stacks of `stacks` that run when a macro runs: those that start
/// with "When this macro runs".
pub(crate) fn runnable(stacks: &[model::BlockStack]) -> Vec<Vec<Block>> {
    started_by(stacks, &Block::WhenMacroRuns)
}

/// The stacks of `stacks` that start when timer `timer` ends: those that
/// start with "When timer `timer` ends" (ADR-0014).
pub(crate) fn runnable_when_ended(stacks: &[model::BlockStack], timer: &str) -> Vec<Vec<Block>> {
    started_by(
        stacks,
        &Block::WhenTimerEnds {
            timer: Some(timer.to_string()),
        },
    )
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
