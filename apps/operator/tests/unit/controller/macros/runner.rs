use crate::controller::macros::runner::actions::{Action, TimerDoes, VolumeOf};
use crate::controller::macros::runner::conditions::Facts;
use crate::controller::macros::runner::variables::Variables;
use crate::controller::macros::runner::{Runner, deck_target, runnable, runnable_when_ended};
use model::Block;
use std::time::Duration;

fn actions(blocks: Vec<Block>) -> Vec<Action> {
    let mut runner = Runner::new(blocks);
    let mut variables = Variables::default();
    // A condition holds when it is "is" (not "is not"), for the tests.
    std::iter::from_fn(|| runner.next_action(&mut variables, &|condition, _| !condition.negated))
        .collect()
}

#[test]
fn blocks_run_in_order() {
    assert_eq!(
        actions(vec![
            Block::WhenMacroRuns,
            Block::Forward { slides: 2.into() },
            Block::Wait { tenths: 15.into() },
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
            Block::Timer { timer: Some(3) },
            Block::StartTimer {
                timer: Some(3).into()
            },
            Block::StartTimer { timer: None.into() },
            Block::StopTimer {
                timer: Some(3).into()
            },
            Block::AddTime {
                time: "1:00".into(),
                timer: Some(3).into(),
            },
            Block::ResetTimer {
                timer: Some(3).into()
            },
        ]),
        vec![
            Action::Timer {
                timer: 3,
                does: TimerDoes::Start
            },
            Action::Timer {
                timer: 3,
                does: TimerDoes::Stop
            },
            Action::Timer {
                timer: 3,
                does: TimerDoes::Add("1:00".into())
            },
            Action::Timer {
                timer: 3,
                does: TimerDoes::Reset
            },
        ]
    );
    let facts = Facts {
        timers: [(3, (true, false))].into_iter().collect(),
        ..Facts::default()
    };
    let check = |running: bool, timer: Option<i64>| model::Condition {
        left: None,
        right: None,
        negated: false,
        timer: Some(model::TimerCondition {
            timer: timer.into(),
            running,
        }),
    };
    assert!(
        facts.holds(&check(false, Some(3)), &Variables::default()),
        "done"
    );
    assert!(
        !facts.holds(&check(true, Some(3)), &Variables::default()),
        "not running"
    );
    assert!(
        !facts.holds(&check(false, Some(9)), &Variables::default()),
        "deleted"
    );
    assert!(!facts.holds(&check(false, None), &Variables::default()));
    let stacks = vec![model::BlockStack {
        x: 0,
        y: 0,
        blocks: vec![Block::WhenTimerEnds { timer: Some(3) }, Block::Black],
    }];
    assert_eq!(runnable_when_ended(&stacks, 3).len(), 1);
    assert!(runnable_when_ended(&stacks, 4).is_empty());
    assert!(runnable(&stacks).is_empty());
}

#[test]
fn volume_blocks_set_their_volumes() {
    assert_eq!(
        actions(vec![
            Block::WhenMacroRuns,
            Block::SetOutputVolume { percent: 80.into() },
            Block::SetMonitorVolume { percent: 0.into() },
            Block::SetSlideVolume { percent: 40.into() },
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
                times: 2.into(),
                body: vec![
                    Block::Forward { slides: 1.into() },
                    Block::Repeat {
                        times: 2.into(),
                        body: vec![Block::Black],
                    },
                ],
            },
            Block::Back { slides: 1.into() },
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
            times: 5.into(),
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
                prop: Some(2).into(),
                display: "Front".into()
            },
            Block::HideProp {
                prop: Some(2).into()
            },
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
                else_body: vec![Block::Forward { slides: 1.into() }],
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

#[test]
fn set_blocks_give_places_their_values_and_say_when_they_change() {
    let set = |number: &str| Block::SetVariable {
        name: "count".into(),
        value: model::VariableValue::Number(number.into()),
    };
    assert_eq!(
        actions(vec![
            Block::WhenMacroRuns,
            // Blank: the count does nothing.
            Block::Forward {
                slides: model::Input::Variable("count".into()),
            },
            set("2"),
            Block::Forward {
                slides: model::Input::Variable("count".into()),
            },
            // The same value again isn't a change.
            set("2"),
            Block::Repeat {
                times: model::Input::Variable("count".into()),
                body: vec![Block::Black],
            },
        ]),
        vec![
            Action::Changed("count".into()),
            Action::Forward(2),
            Action::Black(None),
            Action::Black(None),
        ]
    );
}

#[test]
fn stacks_start_when_their_variable_changes() {
    let stacks = vec![
        model::BlockStack {
            x: 0,
            y: 0,
            blocks: vec![Block::WhenMacroRuns],
        },
        model::BlockStack {
            x: 0,
            y: 0,
            blocks: vec![
                Block::WhenVariableChanges {
                    variable: Some("count".into()),
                },
                Block::Black,
            ],
        },
    ];
    let started = crate::controller::macros::runner::runnable_when_changed(&stacks, "count");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].0, 1, "its place among the stacks");
    assert!(crate::controller::macros::runner::runnable_when_changed(&stacks, "other").is_empty());
}
