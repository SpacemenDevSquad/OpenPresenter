use crate::controller::editor::lines::LineRows;
use crate::ui::EditorElement;
use model::{Line, LinePoint, SlideSize};
use slint::Model;

/// A drag ends when what is pressed is made anew.
#[test]
fn rows_are_changed_in_place_while_a_point_is_dragged() {
    let rows = LineRows::default();
    let shown = |line: &Line| {
        let mut row = EditorElement::default();
        rows.show(line, &[1], &mut row);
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
    let selected: Vec<bool> = after.points.iter().map(|point| point.selected).collect();
    assert_eq!(selected, [false, true, false]);
    assert_eq!(after.points.row_data(1).expect("a point").y, 900);
    assert_eq!(after.pieces.row_count(), 24);
}
