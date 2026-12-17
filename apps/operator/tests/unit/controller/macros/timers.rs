use crate::controller::macros::timers::shows_timer;
use model::TextValue;

#[test]
fn joined_text_and_timers_show_one_after_the_other() {
    let text = TextValue::Join {
        join: Box::new((
            TextValue::Text("Starts in ".into()),
            TextValue::Timer {
                timer: "service".into(),
            },
        )),
    };
    assert!(shows_timer(&text));
    assert!(!shows_timer(&TextValue::Text("Welcome".into())));
}
