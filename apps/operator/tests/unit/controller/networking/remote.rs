use super::*;

#[test]
fn pairing_codes_are_split_in_two_to_compare_at_a_glance() {
    assert_eq!(dashed_code("042917"), "042-917");
    // Anything else is shown as it came.
    assert_eq!(dashed_code("12345"), "12345");
}
