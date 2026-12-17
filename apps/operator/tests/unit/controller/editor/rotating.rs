use crate::controller::editor::rotating::handle_rotation;

#[test]
fn the_turn_handle_snaps_to_right_angles_and_steps_with_shift() {
    assert_eq!(handle_rotation(37.4, false), 37);
    assert_eq!(handle_rotation(87.0, false), 90, "close to a right angle");
    assert_eq!(handle_rotation(-2.0, false), 0);
    assert_eq!(handle_rotation(-30.0, false), 330, "kept between 0 and 359");
    assert_eq!(handle_rotation(37.4, true), 30, "15° steps");
    assert_eq!(handle_rotation(361.0, false), 0);
}
