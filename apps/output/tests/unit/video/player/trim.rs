use crate::video::player::trim::first_part;

#[test]
fn carrying_on_starts_in_the_right_part() {
    let parts = [(0, Some(500)), (1500, Some(2500)), (3000, None)];
    assert_eq!(first_part(&parts, None), Some(((0, Some(500)), 1)));
    assert_eq!(
        first_part(&parts, Some(2000)),
        Some(((2000, Some(2500)), 2))
    );
    assert_eq!(
        first_part(&parts, Some(1000)),
        Some(((1500, Some(2500)), 2)),
        "in a skip: from the next part"
    );
    assert_eq!(first_part(&parts, Some(9000)), Some(((9000, None), 3)));
    assert_eq!(first_part(&[], Some(1)), None);
}
