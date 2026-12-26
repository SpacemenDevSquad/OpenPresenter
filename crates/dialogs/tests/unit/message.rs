use super::*;

#[test]
fn each_button_gives_its_own_answer() {
    assert_eq!(Answer::of_button(0, 3), Answer::First);
    assert_eq!(Answer::of_button(1, 3), Answer::Second);
    assert_eq!(Answer::of_button(2, 3), Answer::Third);
}

#[test]
fn closing_or_an_odd_answer_chooses_the_last_button() {
    assert_eq!(Answer::of_button(usize::MAX, 1), Answer::First);
    assert_eq!(Answer::of_button(2, 2), Answer::Second);
    assert_eq!(Answer::of_button(7, 3), Answer::Third);
}

#[test]
fn there_is_one_label_per_button() {
    assert_eq!(Buttons::Ok.labels().len(), 1);
    let two = Buttons::Two("Delete".into(), "Cancel".into());
    assert_eq!(two.labels(), ["Delete", "Cancel"]);
    let three = Buttons::Three("Save".into(), "Don't Save".into(), "Cancel".into());
    assert_eq!(three.labels(), ["Save", "Don't Save", "Cancel"]);
}
