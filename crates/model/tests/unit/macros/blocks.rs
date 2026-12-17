use crate::macros::blocks::{Block, Condition, TextValue};

#[test]
fn class_text_reads_old_plain_text_and_keeps_timers_and_joins() {
    let old: Block = serde_json::from_str(r#"{"SetClassText":{"class":"title","text":"Welcome"}}"#)
        .expect("plain text, as saved before timers");
    assert_eq!(
        old,
        Block::SetClassText {
            class: "title".into(),
            text: TextValue::Text("Welcome".into())
        }
    );
    let joined = Block::SetClassText {
        class: "clock".into(),
        text: TextValue::Join {
            join: Box::new((
                TextValue::Text("Starts in ".into()),
                TextValue::Timer {
                    timer: "service".into(),
                },
            )),
        },
    };
    let saved = serde_json::to_string(&joined).expect("saves");
    assert_eq!(
        serde_json::from_str::<Block>(&saved).expect("reads"),
        joined
    );
    // An "is" condition saved before timers reads with no timer check.
    let condition: Condition =
        serde_json::from_str(r#"{"left":null,"right":null,"negated":false}"#).expect("reads");
    assert!(condition.timer.is_none());
}
