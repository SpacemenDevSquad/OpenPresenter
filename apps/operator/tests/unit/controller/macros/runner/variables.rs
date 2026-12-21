use crate::controller::macros::runner::variables::{Held, Variables, number_text};
use model::{Input, TextValue, VariableValue};

fn number(text: &str) -> VariableValue {
    VariableValue::Number(Input::Set(text.into()))
}

#[test]
fn setting_says_whether_it_changed() {
    let mut variables = Variables::default();
    assert!(
        variables.get("count").is_none(),
        "every variable starts blank"
    );
    assert!(variables.set("count", &number("3")));
    assert!(!variables.set("count", &number(" 3.0 ")), "the same number");
    assert!(variables.set("count", &number("4")));
    assert_eq!(variables.get("count"), Some(&Held::Number(4.0)));
    // Not a number: blank again.
    assert!(variables.set("count", &number("lots")));
    assert!(variables.get("count").is_none());
}

#[test]
fn places_take_a_variables_value() {
    let mut variables = Variables::default();
    variables.set("count", &number("2.46"));
    let count = Input::Variable("count".into());
    assert_eq!(variables.whole(&count, 1.0, 999), Some(2));
    assert_eq!(variables.whole(&count, 10.0, 36_000), Some(25), "tenths");
    assert_eq!(variables.whole(&Input::Set(7), 1.0, 999), Some(7));
    assert_eq!(
        variables.whole(&Input::Variable("missing".into()), 1.0, 999),
        None,
        "a blank variable gives nothing"
    );
    variables.set("big", &number("5000"));
    assert_eq!(
        variables.whole(&Input::Variable("big".into()), 1.0, 100),
        Some(100)
    );
    variables.set("stage", &VariableValue::Display(Input::Set("Stage".into())));
    assert_eq!(variables.display(&Input::Variable("stage".into())), "Stage");
    assert_eq!(
        variables.display(&Input::Variable("count".into())),
        "",
        "not a display"
    );
}

#[test]
fn text_takes_variables_and_numbers() {
    let mut variables = Variables::default();
    variables.set("count", &number("3"));
    variables.set(
        "word",
        &VariableValue::Text(TextValue::Text("Doors".into())),
    );
    let text = TextValue::Join {
        join: Box::new((
            TextValue::Variable {
                variable: "word".into(),
            },
            TextValue::Variable {
                variable: "count".into(),
            },
        )),
    };
    assert_eq!(
        variables.text(&text),
        TextValue::Join {
            join: Box::new((TextValue::Text("Doors".into()), TextValue::Text("3".into()))),
        }
    );
    assert_eq!(variables.plain(&Input::Variable("count".into())), "3");
    // A text variable set from another takes its value then.
    variables.set(
        "copy",
        &VariableValue::Text(TextValue::Variable {
            variable: "word".into(),
        }),
    );
    assert_eq!(
        variables.get("copy"),
        Some(&Held::Text(TextValue::Text("Doors".into())))
    );
}

#[test]
fn numbers_show_without_needless_decimals() {
    assert_eq!(number_text(3.0), "3");
    assert_eq!(number_text(-1.0), "-1");
    assert_eq!(number_text(2.5), "2.5");
}
