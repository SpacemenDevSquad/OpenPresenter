use crate::{Block, BlockStack, Condition, Macro, ScreenChoice, Variable};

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
