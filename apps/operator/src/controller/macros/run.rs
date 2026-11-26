//! Running a macro (ADR-0068), with no UI or timers: a [`Runner`] steps
//! through one stack of blocks and hands out what to do next, one action
//! at a time. The controller carries the actions out, and waits where a
//! "Wait" block says to before asking for the next.

use model::Block;
use std::time::Duration;

/// Something a running macro does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Action {
    /// Moves the live slide on this many times (as the → key).
    Forward(u32),
    /// Moves the live slide back this many times (as the ← key).
    Back(u32),
    /// Blacks out one display (by label), or every display with `None`.
    Black(Option<String>),
    /// Brings one display (or every display) back from black.
    Clear(Option<String>),
    /// Waits this long before the next action.
    Wait(Duration),
}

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
pub(super) struct Runner {
    frames: Vec<Frame>,
}

impl Runner {
    /// Runs `blocks` (a stack, its "When this macro runs" block included).
    pub(super) fn new(blocks: Vec<Block>) -> Self {
        Self {
            frames: vec![Frame {
                blocks,
                next: 0,
                again: 0,
            }],
        }
    }

    /// What to do next, or `None` when the stack is done.
    pub(super) fn next_action(&mut self) -> Option<Action> {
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
                Block::WhenMacroRuns => continue,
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
                Block::Wait { tenths } => {
                    Action::Wait(Duration::from_millis(u64::from(tenths) * 100))
                }
            };
            return Some(action);
        }
    }
}

/// The stacks of `stacks` that run when a macro runs: those that start
/// with "When this macro runs".
pub(super) fn runnable(stacks: &[model::BlockStack]) -> Vec<Vec<Block>> {
    stacks
        .iter()
        .filter(|stack| stack.blocks.first() == Some(&Block::WhenMacroRuns))
        .map(|stack| stack.blocks.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actions(blocks: Vec<Block>) -> Vec<Action> {
        let mut runner = Runner::new(blocks);
        std::iter::from_fn(|| runner.next_action()).collect()
    }

    #[test]
    fn blocks_run_in_order() {
        assert_eq!(
            actions(vec![
                Block::WhenMacroRuns,
                Block::Forward { slides: 2 },
                Block::Wait { tenths: 15 },
                Block::BlackDisplay {
                    display: "Front".into()
                },
                Block::Clear,
            ]),
            vec![
                Action::Forward(2),
                Action::Wait(Duration::from_millis(1500)),
                Action::Black(Some("Front".into())),
                Action::Clear(None),
            ]
        );
    }

    #[test]
    fn repeat_runs_its_blocks_that_many_times_then_carries_on() {
        assert_eq!(
            actions(vec![
                Block::WhenMacroRuns,
                Block::Repeat {
                    times: 2,
                    body: vec![
                        Block::Forward { slides: 1 },
                        Block::Repeat {
                            times: 2,
                            body: vec![Block::Black],
                        },
                    ],
                },
                Block::Back { slides: 1 },
            ]),
            vec![
                Action::Forward(1),
                Action::Black(None),
                Action::Black(None),
                Action::Forward(1),
                Action::Black(None),
                Action::Black(None),
                Action::Back(1),
            ]
        );
        // An empty "repeat" does nothing.
        assert_eq!(
            actions(vec![Block::Repeat {
                times: 5,
                body: Vec::new()
            }]),
            Vec::new()
        );
    }

    #[test]
    fn only_stacks_under_when_this_macro_runs_run() {
        let stacks = vec![
            model::BlockStack {
                x: 0,
                y: 0,
                blocks: vec![Block::WhenMacroRuns, Block::Black],
            },
            model::BlockStack {
                x: 0,
                y: 0,
                blocks: vec![Block::Clear],
            },
        ];
        assert_eq!(
            runnable(&stacks),
            vec![vec![Block::WhenMacroRuns, Block::Black]]
        );
    }
}
