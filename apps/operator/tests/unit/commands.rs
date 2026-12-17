use crate::commands::Choice;
use crate::commands::list::COMMANDS;

#[test]
fn choices_are_saved_and_read_back() {
    let undo = COMMANDS
        .iter()
        .find(|command| command.id == "undo")
        .expect("undo");
    assert_eq!(Choice::from_setting(None), Choice::Default);
    assert_eq!(Choice::from_setting(Some("none")).key(undo), None);
    let f1 = crate::hotkeys::parse("F1").expect("F1");
    let choice = Choice::Key(f1);
    assert_eq!(Choice::from_setting(Some(&choice.setting())), choice);
    assert_eq!(choice.key(undo), Some(f1));
    assert_eq!(Choice::Default.key(undo), undo.default_key());
    assert_eq!(Choice::from_setting(Some("garbage")), Choice::Default);
}
