use crate::{
    Block, BlockStack, Condition, Macro, ScreenChoice, TextValue, TimerCondition, Variable,
};

fn stack(blocks: Vec<Block>) -> BlockStack {
    BlockStack { x: 0, y: 0, blocks }
}

#[test]
fn choices_naming_the_old_library_are_cleared() {
    let shared = Macro {
        name: "Walk-in".into(),
        stacks: vec![stack(vec![
            Block::WhenMacroRuns,
            Block::StartMacro { macro_id: Some(4) },
            Block::ShowPropOn {
                prop: Some(2),
                display: "Stage".into(),
            },
            Block::Repeat {
                times: 2,
                body: vec![Block::SetScreen {
                    display: "Stage".into(),
                    screen: Some(ScreenChoice::Screen(7)),
                }],
            },
            Block::IfElse {
                condition: Some(Condition {
                    left: Some(Variable::Prop(Some(3))),
                    right: Some(Variable::Display("Lobby".into())),
                    negated: false,
                    timer: None,
                }),
                body: vec![Block::HideProp { prop: Some(1) }],
                else_body: vec![Block::SetScreen {
                    display: "Lobby".into(),
                    screen: Some(ScreenChoice::Default),
                }],
            },
        ])],
        pinned: true,
        hotkey: Some("F5".into()),
        ..Macro::default()
    };
    let arrived = shared.imported();
    assert_eq!(
        arrived.stacks,
        vec![stack(vec![
            Block::WhenMacroRuns,
            Block::StartMacro { macro_id: None },
            Block::ShowPropOn {
                prop: None,
                display: "Stage".into(),
            },
            Block::Repeat {
                times: 2,
                body: vec![Block::SetScreen {
                    display: "Stage".into(),
                    screen: None,
                }],
            },
            Block::IfElse {
                condition: Some(Condition {
                    left: Some(Variable::Prop(None)),
                    right: Some(Variable::Display("Lobby".into())),
                    negated: false,
                    timer: None,
                }),
                body: vec![Block::HideProp { prop: None }],
                else_body: vec![Block::SetScreen {
                    display: "Lobby".into(),
                    screen: Some(ScreenChoice::Default),
                }],
            },
        ])]
    );
    assert_eq!(arrived.name, "Walk-in");
    assert!(!arrived.pinned);
    assert_eq!(arrived.hotkey, None);
}

#[test]
fn timer_choices_are_cleared() {
    let joined = |timer| TextValue::Join {
        join: Box::new((
            TextValue::Text("Starts in ".into()),
            TextValue::Timer { timer },
        )),
    };
    let shared = Macro {
        stacks: vec![
            stack(vec![
                Block::WhenTimerEnds { timer: Some(1) },
                Block::StartTimer { timer: Some(2) },
                Block::AddTime {
                    time: "1:00".into(),
                    timer: Some(2),
                },
                Block::SetClassText {
                    class: "clock".into(),
                    text: joined(Some(2)),
                },
                Block::If {
                    condition: Some(Condition {
                        left: None,
                        right: None,
                        negated: false,
                        timer: Some(TimerCondition {
                            timer: Some(2),
                            running: true,
                        }),
                    }),
                    body: vec![Block::ResetTimer { timer: Some(2) }],
                },
            ]),
            stack(vec![Block::Timer { timer: Some(5) }]),
        ],
        ..Macro::default()
    };
    let arrived = shared.imported();
    assert_eq!(
        arrived.stacks,
        vec![
            stack(vec![
                Block::WhenTimerEnds { timer: None },
                Block::StartTimer { timer: None },
                Block::AddTime {
                    time: "1:00".into(),
                    timer: None,
                },
                Block::SetClassText {
                    class: "clock".into(),
                    text: joined(None),
                },
                Block::If {
                    condition: Some(Condition {
                        left: None,
                        right: None,
                        negated: false,
                        timer: Some(TimerCondition {
                            timer: None,
                            running: true,
                        }),
                    }),
                    body: vec![Block::ResetTimer { timer: None }],
                },
            ]),
            stack(vec![Block::Timer { timer: None }]),
        ]
    );
}
