use crate::controller::macros::runner::actions::{Action, TimerDoes, VolumeOf};
use crate::controller::macros::runner::conditions::Facts;
use crate::controller::macros::runner::{Runner, deck_target, runnable, runnable_when_ended};
use model::Block;
use std::time::Duration;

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
    let deck =
        |slides: usize| model::Item::deck("Deck", size, vec![model::Slide::blank(size); slides]);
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
