use super::fonts_to_carry;

#[test]
fn bundled_families_are_never_carried() {
    let carried = fonts_to_carry(&["Noto Sans".into(), "montserrat".into()]);
    assert!(carried.files.is_empty());
    assert!(carried.left_out.is_empty());
}

#[test]
fn a_family_this_computer_lacks_carries_nothing() {
    let carried = fonts_to_carry(&["No Such Family 7Q".into()]);
    assert!(carried.files.is_empty());
    assert!(carried.left_out.is_empty());
}
