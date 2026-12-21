use crate::macros::blocks::{Block, Condition, TextValue};
use crate::macros::variables::{Input, Side, VariableKind, VariableValue};

/// Saves `block` as JSON and reads it back.
fn round_trip(block: &Block) -> Block {
    let saved = serde_json::to_string(block).expect("saves");
    serde_json::from_str(&saved).expect("reads")
}

#[test]
fn text_with_timers_joins_and_variables_reads_back() {
    let joined = Block::SetClassText {
        class: Input::Variable("which".into()),
        text: TextValue::Join {
            join: Box::new((
                TextValue::Text("Starts in ".into()),
                TextValue::Join {
                    join: Box::new((
                        TextValue::Timer { timer: Some(3) },
                        TextValue::Variable {
                            variable: "note".into(),
                        },
                    )),
                },
            )),
        },
    };
    assert_eq!(round_trip(&joined), joined);
}

#[test]
fn variable_blocks_read_back() {
    for block in [
        Block::SetVariable {
            name: "count".into(),
            value: VariableValue::Number(Input::Set("2.5".into())),
        },
        Block::SetVariable {
            name: "stage".into(),
            value: VariableValue::Display(Input::Variable("other".into())),
        },
        Block::Named {
            name: "count".into(),
            kind: VariableKind::Number,
        },
        Block::WhenVariableChanges {
            variable: Some("count".into()),
        },
        Block::Forward {
            slides: Input::Variable("count".into()),
        },
        Block::Compare(Condition {
            left: Some(Side::Named("count".into())),
            right: Some(Side::Typed("3".into())),
            negated: false,
            timer: None,
        }),
    ] {
        assert_eq!(round_trip(&block), block);
    }
}

#[test]
fn a_blank_value_is_of_its_kind() {
    for kind in VariableKind::ALL {
        assert_eq!(VariableValue::blank(kind).kind(), kind);
    }
}
