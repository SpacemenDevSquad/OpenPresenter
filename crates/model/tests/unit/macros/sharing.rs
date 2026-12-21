use crate::{
    Block, BlockStack, Condition, Input, Macro, ScreenChoice, Side, TextValue, TimerCondition,
    Variable, VariableValue,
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
                prop: Some(2).into(),
                display: "Stage".into(),
            },
            Block::Repeat {
                times: 2.into(),
                body: vec![Block::SetScreen {
                    display: "Stage".into(),
                    screen: Some(ScreenChoice::Screen(7)).into(),
                }],
            },
            Block::IfElse {
                condition: Some(Condition {
                    left: Some(Side::Variable(Variable::Prop(Some(3)))),
                    right: Some(Side::Variable(Variable::Display("Lobby".into()))),
                    negated: false,
                    timer: None,
                }),
                body: vec![Block::HideProp {
                    prop: Some(1).into(),
                }],
                else_body: vec![Block::SetScreen {
                    display: "Lobby".into(),
                    screen: Some(ScreenChoice::Default).into(),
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
                prop: None.into(),
                display: "Stage".into(),
            },
            Block::Repeat {
                times: 2.into(),
                body: vec![Block::SetScreen {
                    display: "Stage".into(),
                    screen: None.into(),
                }],
            },
            Block::IfElse {
                condition: Some(Condition {
                    left: Some(Side::Variable(Variable::Prop(None))),
                    right: Some(Side::Variable(Variable::Display("Lobby".into()))),
                    negated: false,
                    timer: None,
                }),
                body: vec![Block::HideProp { prop: None.into() }],
                else_body: vec![Block::SetScreen {
                    display: "Lobby".into(),
                    screen: Some(ScreenChoice::Default).into(),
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
                Block::StartTimer {
                    timer: Some(2).into(),
                },
                Block::AddTime {
                    time: "1:00".into(),
                    timer: Some(2).into(),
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
                            timer: Some(2).into(),
                            running: true,
                        }),
                    }),
                    body: vec![Block::ResetTimer {
                        timer: Some(2).into(),
                    }],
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
                Block::StartTimer { timer: None.into() },
                Block::AddTime {
                    time: "1:00".into(),
                    timer: None.into(),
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
                            timer: None.into(),
                            running: true,
                        }),
                    }),
                    body: vec![Block::ResetTimer { timer: None.into() }],
                },
            ]),
            stack(vec![Block::Timer { timer: None }]),
        ]
    );
}

#[test]
fn variables_keep_their_names_and_lose_their_choices() {
    let shared = Macro {
        stacks: vec![stack(vec![
            Block::SetVariable {
                name: "logo".into(),
                value: VariableValue::Prop(Input::Set(Some(3))),
            },
            Block::SetVariable {
                name: "count".into(),
                value: VariableValue::Number(Input::Set("2".into())),
            },
            Block::ShowProp {
                prop: Input::Variable("logo".into()),
            },
        ])],
        ..Macro::default()
    };
    let arrived = shared.imported();
    assert_eq!(
        arrived.stacks,
        vec![stack(vec![
            Block::SetVariable {
                name: "logo".into(),
                value: VariableValue::Prop(Input::Set(None)),
            },
            Block::SetVariable {
                name: "count".into(),
                value: VariableValue::Number(Input::Set("2".into())),
            },
            Block::ShowProp {
                prop: Input::Variable("logo".into()),
            },
        ])]
    );
}
