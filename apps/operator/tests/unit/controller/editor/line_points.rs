use crate::controller::editor::line_points::{at_angle_step, moved, pressed_points};
use model::LinePoint;

#[test]
fn shift_turns_an_end_in_steps_and_keeps_its_distance() {
    let neighbor = LinePoint { x: 100, y: 100 };
    let turned = |x, y| {
        let end = at_angle_step(neighbor, LinePoint { x, y });
        (end.x, end.y)
    };
    assert_eq!(turned(600, 130), (601, 100), "level");
    assert_eq!(turned(590, 610), (600, 600), "45 degrees");
    assert_eq!(turned(100, 100), (100, 100));
}

#[test]
fn a_press_selects_one_point_and_command_several() {
    assert_eq!(pressed_points(&[], 2, false), [2]);
    assert_eq!(pressed_points(&[2], 0, false), [0], "another instead");
    assert_eq!(pressed_points(&[2], 0, true), [2, 0], "both");
    assert_eq!(pressed_points(&[2, 0], 2, true), [0], "and out again");
    // Pressed to drag them together.
    assert_eq!(pressed_points(&[2, 0], 2, false), [2, 0]);
}

#[test]
fn selected_points_move_together() {
    let points = [(0, 0), (10, 50), (20, 0)].map(|(x, y)| LinePoint { x, y });
    let after = moved(&points, &[0, 2], 5, -3);
    let after: Vec<_> = after.iter().map(|point| (point.x, point.y)).collect();
    assert_eq!(after, [(5, -3), (10, 50), (25, -3)]);
}
