use crate::controller::editor::lines::{LineRows, at_angle_step};
use crate::ui::EditorElement;
use model::{Line, LinePoint, SlideSize};
use slint::Model;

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

/// A drag ends when what is pressed is made anew.
#[test]
fn rows_are_changed_in_place_while_a_point_is_dragged() {
    let rows = LineRows::default();
    let shown = |line: &Line| {
        let mut row = EditorElement::default();
        rows.show(line, &mut row);
        row
    };
    let mut line = Line::new_on(SlideSize::WIDESCREEN);
    assert_eq!(shown(&line).pieces.row_count(), 1, "straight");
    line.add_point(LinePoint { x: 960, y: 540 });
    let before = shown(&line);
    let mut points = line.points();
    points[1].y = 900;
    line.set_points(&points);
    let after = shown(&line);
    assert!(before.points == after.points && before.pieces == after.pieces);
    assert_eq!(after.points.row_data(1).expect("a point").y, 900);
    assert_eq!(after.pieces.row_count(), 24);
}
