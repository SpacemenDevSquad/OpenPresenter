use super::PaletteChoices;
use crate::controller::macros::canvas::kinds::{FORWARD, SHOW_PROP_ON, START_TIMER};
use crate::controller::macros::canvas::values::{Choice, Value};

#[test]
fn a_palette_block_keeps_what_its_menus_chose() {
    let mut palette = PaletteChoices::default();
    // "show prop … on …": a prop, then a display.
    assert_eq!(palette.menu_of(SHOW_PROP_ON, 0), Some(Some(Choice::Prop)));
    assert_eq!(palette.menu_of(SHOW_PROP_ON, 1), Some(None));
    assert!(palette.choose(SHOW_PROP_ON, 0, Value::Prop(Some(7))));
    assert!(palette.choose(SHOW_PROP_ON, 1, Value::Display("Left".into())));
    assert_eq!(
        palette.values(SHOW_PROP_ON),
        [Value::Prop(Some(7)), Value::Display("Left".into())]
    );
    // Choosing the same again changes nothing; another kind of value
    // doesn't fit.
    assert!(!palette.choose(SHOW_PROP_ON, 0, Value::Prop(Some(7))));
    assert!(!palette.choose(SHOW_PROP_ON, 0, Value::Timer(Some(1))));
    // Other kinds keep their own.
    assert!(palette.choose(START_TIMER, 0, Value::Timer(Some(3))));
    assert_eq!(palette.values(START_TIMER)[0], Value::Timer(Some(3)));
    // A typed place has no menu.
    assert_eq!(palette.menu_of(FORWARD, 0), None);
    assert!(!palette.choose(FORWARD, 0, Value::Count(4)));
    assert_eq!(palette.values(FORWARD)[0], Value::Count(1));
}
