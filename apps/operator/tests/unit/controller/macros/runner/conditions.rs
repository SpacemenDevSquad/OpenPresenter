use crate::controller::macros::runner::conditions::Facts;
use crate::controller::macros::runner::variables::Variables;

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
    let none = Variables::default();
    let is = |left: Variable, right: Variable| Condition {
        left: Some(model::Side::Variable(left)),
        right: Some(model::Side::Variable(right)),
        negated: false,
        timer: None,
    };
    let prop = || Variable::Prop(Some(7));
    let front = || Variable::Display("Front".into());
    let back = || Variable::Display("Back".into());
    let lyrics = || Variable::Screen(Some(ScreenChoice::Screen(3)));
    let default = || Variable::Screen(Some(ScreenChoice::Default));
    assert!(facts.holds(&is(prop(), front()), &none), "overlaying");
    assert!(facts.holds(&is(front(), prop()), &none), "either order");
    assert!(!facts.holds(&is(prop(), back()), &none));
    assert!(
        facts.holds(&is(prop(), lyrics()), &none),
        "on a display set to it"
    );
    assert!(!facts.holds(&is(prop(), default()), &none));
    assert!(facts.holds(&is(front(), lyrics()), &none), "set to");
    assert!(
        facts.holds(&is(back(), default()), &none),
        "no screen: the default"
    );
    assert!(facts.holds(&is(front(), front()), &none), "the same one");
    assert!(!facts.holds(&is(front(), back()), &none));
    let mut not = is(prop(), back());
    not.negated = true;
    assert!(facts.holds(&not, &none), "is not");
    let empty = Condition {
        left: Some(model::Side::Variable(prop())),
        right: None,
        negated: true,
        timer: None,
    };
    assert!(!facts.holds(&empty, &none), "an empty side never holds");
}

#[test]
fn variables_compare_with_typed_values_and_their_own_kind() {
    use model::{Condition, Input, Side, VariableValue};
    let facts = Facts {
        displays: vec!["Front".into()],
        screens: [("Front".to_string(), 3)].into_iter().collect(),
        ..Facts::default()
    };
    let mut variables = Variables::default();
    variables.set("count", &VariableValue::Number(Input::Set("3".into())));
    variables.set(
        "word",
        &VariableValue::Text(model::TextValue::Text("Hello".into())),
    );
    variables.set("stage", &VariableValue::Display(Input::Set("Front".into())));
    let is = |left: Side, right: Side| Condition {
        left: Some(left),
        right: Some(right),
        negated: false,
        timer: None,
    };
    let named = |name: &str| Side::Named(name.into());
    let typed = |text: &str| Side::Typed(text.into());
    assert!(
        facts.holds(&is(named("count"), typed("3.0")), &variables),
        "as numbers"
    );
    assert!(!facts.holds(&is(named("count"), typed("4")), &variables));
    assert!(
        facts.holds(&is(typed("hello"), named("word")), &variables),
        "case ignored"
    );
    let lyrics = Side::Variable(model::Variable::Screen(Some(model::ScreenChoice::Screen(
        3,
    ))));
    assert!(
        facts.holds(&is(named("stage"), lyrics), &variables),
        "a display variable is set to it"
    );
    assert!(
        !facts.holds(&is(named("blank"), typed("")), &variables),
        "a blank variable never holds"
    );
    let mut not = is(named("blank"), typed("3"));
    not.negated = true;
    assert!(!facts.holds(&not, &variables), "nor does its is not");
}
