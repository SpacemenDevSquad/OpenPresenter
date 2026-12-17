use crate::controller::macros::runner::conditions::Facts;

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
    let is = |left: Variable, right: Variable| Condition {
        left: Some(left),
        right: Some(right),
        negated: false,
        timer: None,
    };
    let prop = || Variable::Prop(Some(7));
    let front = || Variable::Display("Front".into());
    let back = || Variable::Display("Back".into());
    let lyrics = || Variable::Screen(Some(ScreenChoice::Screen(3)));
    let default = || Variable::Screen(Some(ScreenChoice::Default));
    assert!(facts.holds(&is(prop(), front())), "overlaying");
    assert!(facts.holds(&is(front(), prop())), "either order");
    assert!(!facts.holds(&is(prop(), back())));
    assert!(facts.holds(&is(prop(), lyrics())), "on a display set to it");
    assert!(!facts.holds(&is(prop(), default())));
    assert!(facts.holds(&is(front(), lyrics())), "set to");
    assert!(
        facts.holds(&is(back(), default())),
        "no screen: the default"
    );
    assert!(facts.holds(&is(front(), front())), "the same one");
    assert!(!facts.holds(&is(front(), back())));
    let mut not = is(prop(), back());
    not.negated = true;
    assert!(facts.holds(&not), "is not");
    let empty = Condition {
        left: Some(prop()),
        right: None,
        negated: true,
        timer: None,
    };
    assert!(!facts.holds(&empty), "an empty side never holds");
}
