//! Running a macro (ADR-0014), with no UI or timers: a [`Runner`] steps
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
    /// Stops this run of the macro, every stack of it (ADR-0014).
    End,
    /// Starts another macro (`None`: none chosen), and with `wait` waits
    /// for it to finish.
    StartMacro { macro_id: Option<i64>, wait: bool },
    /// Lays a prop (`None`: none chosen) over one display (by label) or
    /// every display.
    ShowProp {
        prop: Option<i64>,
        display: Option<String>,
    },
    /// Takes a prop off one display or every display.
    HideProp {
        prop: Option<i64>,
        display: Option<String>,
    },
    /// Takes every prop off every display.
    HideAllProps,
    /// Moves this many decks on (positive) or back (negative) in the
    /// playlist (ADR-0014).
    Decks(i64),
    /// Gives a display (by label; empty: none chosen) a screen (`None`:
    /// none chosen).
    SetScreen {
        display: String,
        screen: Option<model::ScreenChoice>,
    },
    /// Screens' text boxes of a class show this: text, a timer's time
    /// (kept up to date), or both (ADR-0014).
    ClassText {
        class: String,
        text: model::TextValue,
    },
    /// Does something to one of this macro's timers (ADR-0014).
    Timer { timer: String, does: TimerDoes },
    /// Hides (or shows) screens' elements of a class.
    ClassHidden { class: String, hidden: bool },
    /// Sets a volume, in percent (ADR-0014).
    Volume { which: VolumeOf, percent: u32 },
}

/// What a timer block does to its timer (ADR-0014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TimerDoes {
    /// Counts down for a length, or to a time of day (`until`), as typed;
    /// with `keep_going`, on past zero.
    CountDown {
        time: String,
        until: bool,
        keep_going: bool,
    },
    Stop,
    Pause,
    Resume,
    /// Adds a length as typed ("5:00"; "-1:00" takes a minute off).
    Add(String),
}

/// Which volume a volume block sets (ADR-0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VolumeOf {
    /// Audio Output's (kept, as the Settings slider).
    Output,
    /// Audio Monitoring's (kept).
    Monitor,
    /// The live slide's, until another slide goes live.
    Slide,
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

    /// What to do next, or `None` when the stack is done. `holds` says
    /// whether an "if"'s condition holds now (ADR-0014).
    pub(super) fn next_action(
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
pub(super) fn runnable(stacks: &[model::BlockStack]) -> Vec<Vec<Block>> {
    started_by(stacks, &Block::WhenMacroRuns)
}

/// The stacks of `stacks` that start when timer `timer` ends: those that
/// start with "When timer `timer` ends" (ADR-0014).
pub(super) fn runnable_when_ended(stacks: &[model::BlockStack], timer: &str) -> Vec<Vec<Block>> {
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

/// What conditions are checked against (ADR-0014): the props on screen
/// (as the output engine reports them), the displays added in Settings,
/// and the screen each display is set to (missing: the default look).
#[derive(Debug, Default)]
pub(super) struct Facts {
    pub props: Vec<protocol::PropShown>,
    pub displays: Vec<String>,
    pub screens: std::collections::HashMap<String, i64>,
    /// The running macro's timers, by name: whether each is done (reached
    /// zero) and running (counting, not paused) (ADR-0014).
    pub timers: std::collections::HashMap<String, (bool, bool)>,
}

impl Facts {
    /// Whether `condition` holds:
    /// - a prop and a display: the prop is overlaying that display;
    /// - a prop and a screen: the prop is overlaying a display set to it;
    /// - a display and a screen: the display is set to it;
    /// - two of a kind: they are the same one.
    ///
    /// Either order reads the same; "is not" turns it around. A side left
    /// empty, or nothing chosen, doesn't hold (nor does its "is not").
    pub(super) fn holds(&self, condition: &model::Condition) -> bool {
        use model::Variable::{Display, Prop, Screen};
        // "timer T is done" / "is running" (ADR-0014); a timer never
        // started is neither.
        if let Some(check) = &condition.timer {
            let Some(timer) = &check.timer else {
                return false;
            };
            let (done, running) = self.timers.get(timer).copied().unwrap_or_default();
            return if check.running { running } else { done };
        }
        let (Some(left), Some(right)) = (&condition.left, &condition.right) else {
            return false;
        };
        let chosen = |variable: &model::Variable| match variable {
            Display(display) => !display.is_empty(),
            Prop(prop) => prop.is_some(),
            Screen(screen) => screen.is_some(),
        };
        if !chosen(left) || !chosen(right) {
            return false;
        }
        let holds =
            match (left, right) {
                (Prop(Some(prop)), Display(display)) | (Display(display), Prop(Some(prop))) => {
                    self.overlaying(*prop, display)
                }
                (Prop(Some(prop)), Screen(Some(screen)))
                | (Screen(Some(screen)), Prop(Some(prop))) => self.displays.iter().any(|display| {
                    self.screen_of(display) == *screen && self.overlaying(*prop, display)
                }),
                (Display(display), Screen(Some(screen)))
                | (Screen(Some(screen)), Display(display)) => self.screen_of(display) == *screen,
                (left, right) => left == right,
            };
        holds != condition.negated
    }

    /// Whether prop `prop` is overlaying display `display`.
    fn overlaying(&self, prop: i64, display: &str) -> bool {
        self.props
            .iter()
            .any(|shown| shown.prop == prop && shown.place.on(display))
    }

    /// The screen display `display` is set to.
    fn screen_of(&self, display: &str) -> model::ScreenChoice {
        self.screens
            .get(display)
            .map_or(model::ScreenChoice::Default, |screen| {
                model::ScreenChoice::Screen(*screen)
            })
    }
}

/// Where "forward / back X decks" goes (ADR-0014): from the deck of live
/// slide `live` (numbered across the playlist), `decks` decks on (back
/// when negative), its first slide that can go live. Dividers and decks
/// with no slide that can go live are skipped; it stops at the first or
/// last deck. `None` if nothing is live or there is nowhere to go.
pub(super) fn deck_target(items: &[model::Item], live: Option<usize>, decks: i64) -> Option<usize> {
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
mod tests {
    use super::*;

    fn actions(blocks: Vec<Block>) -> Vec<Action> {
        let mut runner = Runner::new(blocks);
        // A condition holds when it is "is" (not "is not"), for the tests.
        std::iter::from_fn(|| runner.next_action(&|condition| !condition.negated)).collect()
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
    fn timer_blocks_act_on_their_timers_and_timer_checks_hold() {
        assert_eq!(
            actions(vec![
                Block::WhenMacroRuns,
                Block::CreateTimer {
                    name: "service".into()
                },
                Block::CountDown {
                    timer: Some("service".into()),
                    time: "5:00".into(),
                    until: false,
                    keep_going: true,
                },
                Block::CountDown {
                    timer: None,
                    time: "5:00".into(),
                    until: false,
                    keep_going: false,
                },
                Block::PauseTimer {
                    timer: Some("service".into())
                },
            ]),
            vec![
                Action::Timer {
                    timer: "service".into(),
                    does: TimerDoes::CountDown {
                        time: "5:00".into(),
                        until: false,
                        keep_going: true
                    }
                },
                Action::Timer {
                    timer: "service".into(),
                    does: TimerDoes::Pause
                },
            ]
        );
        let facts = Facts {
            timers: [("service".to_string(), (true, false))]
                .into_iter()
                .collect(),
            ..Facts::default()
        };
        let check = |running: bool, timer: Option<&str>| model::Condition {
            left: None,
            right: None,
            negated: false,
            timer: Some(model::TimerCondition {
                timer: timer.map(str::to_string),
                running,
            }),
        };
        assert!(facts.holds(&check(false, Some("service"))), "done");
        assert!(!facts.holds(&check(true, Some("service"))), "not running");
        assert!(!facts.holds(&check(false, Some("never started"))));
        assert!(!facts.holds(&check(false, None)));
        let stacks = vec![model::BlockStack {
            x: 0,
            y: 0,
            blocks: vec![
                Block::WhenTimerEnds {
                    timer: Some("service".into()),
                },
                Block::Black,
            ],
        }];
        assert_eq!(runnable_when_ended(&stacks, "service").len(), 1);
        assert!(runnable_when_ended(&stacks, "doors").is_empty());
        assert!(runnable(&stacks).is_empty());
    }

    #[test]
    fn volume_blocks_set_their_volumes() {
        assert_eq!(
            actions(vec![
                Block::WhenMacroRuns,
                Block::SetOutputVolume { percent: 80 },
                Block::SetMonitorVolume { percent: 0 },
                Block::SetSlideVolume { percent: 40 },
            ]),
            vec![
                Action::Volume {
                    which: VolumeOf::Output,
                    percent: 80
                },
                Action::Volume {
                    which: VolumeOf::Monitor,
                    percent: 0
                },
                Action::Volume {
                    which: VolumeOf::Slide,
                    percent: 40
                },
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
    fn prop_and_macro_blocks_hand_out_their_actions() {
        assert_eq!(
            actions(vec![
                Block::StartMacroAndWait { macro_id: Some(4) },
                Block::ShowPropOn {
                    prop: Some(2),
                    display: "Front".into()
                },
                Block::HideProp { prop: Some(2) },
                Block::HideAllProps,
                Block::EndMacro,
            ]),
            vec![
                Action::StartMacro {
                    macro_id: Some(4),
                    wait: true
                },
                Action::ShowProp {
                    prop: Some(2),
                    display: Some("Front".into())
                },
                Action::HideProp {
                    prop: Some(2),
                    display: None
                },
                Action::HideAllProps,
                Action::End,
            ]
        );
    }

    #[test]
    fn deck_blocks_go_to_the_first_slide_of_another_deck() {
        let size = model::SlideSize::default();
        let deck = |slides: usize| {
            model::Item::deck("Deck", size, vec![model::Slide::blank(size); slides])
        };
        let mut second = deck(3);
        second.slides[0].disabled = true;
        let items = vec![
            deck(2), // slides 0-1
            model::Item::divider("Sermon", model::Color::WHITE),
            second,  // slides 2-4, 2 disabled
            deck(1), // slide 5
        ];
        assert_eq!(
            deck_target(&items, Some(1), 1),
            Some(3),
            "its first enabled slide"
        );
        assert_eq!(deck_target(&items, Some(0), 2), Some(5));
        assert_eq!(
            deck_target(&items, Some(0), 9),
            Some(5),
            "stops at the last deck"
        );
        assert_eq!(deck_target(&items, Some(5), -1), Some(3));
        assert_eq!(deck_target(&items, Some(4), -5), Some(0));
        assert_eq!(deck_target(&items, Some(5), 1), None, "nowhere further");
        assert_eq!(deck_target(&items, None, 1), None, "nothing live");
    }

    #[test]
    fn if_blocks_run_their_blocks_when_the_condition_holds() {
        let holds = model::Condition {
            left: None,
            right: None,
            negated: false,
            timer: None,
        };
        let fails = model::Condition {
            negated: true,
            ..holds.clone()
        };
        assert_eq!(
            actions(vec![
                Block::If {
                    condition: Some(holds.clone()),
                    body: vec![Block::Black],
                },
                Block::If {
                    condition: Some(fails.clone()),
                    body: vec![Block::Clear],
                },
                Block::If {
                    condition: None,
                    body: vec![Block::Clear],
                },
                Block::IfElse {
                    condition: Some(fails),
                    body: vec![Block::Black],
                    else_body: vec![Block::Forward { slides: 1 }],
                },
            ]),
            vec![Action::Black(None), Action::Forward(1)]
        );
    }

    #[test]
    fn conditions_hold_as_the_props_and_screens_are() {
        use model::{Condition, ScreenChoice, Variable};
        let facts = Facts {
            props: vec![protocol::PropShown {
                prop: 7,
                place: protocol::PropPlace::Only(vec!["Front".into()]),
            }],
            displays: vec!["Front".into(), "Back".into()],
            screens: [("Front".to_string(), 3)].into_iter().collect(),
            timers: Default::default(),
        };
        let is = |left: Variable, right: Variable| Condition {
            left: Some(left),
            right: Some(right),
            negated: false,
            timer: None,
        };
        let prop = || Variable::Prop(Some(7));
        let front = || Variable::Display("Front".into());
        let back = || Variable::Display("Back".into());
        let lyrics = || Variable::Screen(Some(ScreenChoice::Screen(3)));
        let default = || Variable::Screen(Some(ScreenChoice::Default));
        assert!(facts.holds(&is(prop(), front())), "overlaying");
        assert!(facts.holds(&is(front(), prop())), "either order");
        assert!(!facts.holds(&is(prop(), back())));
        assert!(facts.holds(&is(prop(), lyrics())), "on a display set to it");
        assert!(!facts.holds(&is(prop(), default())));
        assert!(facts.holds(&is(front(), lyrics())), "set to");
        assert!(
            facts.holds(&is(back(), default())),
            "no screen: the default"
        );
        assert!(facts.holds(&is(front(), front())), "the same one");
        assert!(!facts.holds(&is(front(), back())));
        let mut not = is(prop(), back());
        not.negated = true;
        assert!(facts.holds(&not), "is not");
        let empty = Condition {
            left: Some(prop()),
            right: None,
            negated: true,
            timer: None,
        };
        assert!(!facts.holds(&empty), "an empty side never holds");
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
