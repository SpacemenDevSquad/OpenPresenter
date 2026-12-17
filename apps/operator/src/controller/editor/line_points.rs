//! The points of the selected line: choosing, moving, adding and deleting
//! them (ADR-0006).

use crate::controller::Controller;
use crate::controller::editor::snapping;
use crate::ui::Looks;
use model::{Element, Frame, Line, LinePoint};
use slint::ComponentHandle;

/// How far apart the angles are that a line's end turns through while Shift
/// is held, in degrees.
const ANGLE_STEP: f32 = 15.0;

/// `end` of a line turned about `neighbor` to the nearest [`ANGLE_STEP`].
fn at_angle_step(neighbor: LinePoint, end: LinePoint) -> LinePoint {
    let (along_x, along_y) = ((end.x - neighbor.x) as f32, (end.y - neighbor.y) as f32);
    let angle = along_y.atan2(along_x).to_degrees();
    let stepped = ((angle / ANGLE_STEP).round() * ANGLE_STEP).to_radians();
    let length = along_x.hypot(along_y);
    LinePoint {
        x: neighbor.x + (length * stepped.cos()).round() as i32,
        y: neighbor.y + (length * stepped.sin()).round() as i32,
    }
}

/// A point as a box without a size, for snapping.
fn place_of(point: LinePoint) -> Frame {
    Frame {
        x: point.x,
        y: point.y,
        width: 0,
        height: 0,
        rotation: 0,
    }
}

/// `points` with those numbered `moving` moved by `dx` and `dy`.
fn moved(points: &[LinePoint], moving: &[usize], dx: i32, dy: i32) -> Vec<LinePoint> {
    let mut points = points.to_vec();
    for &number in moving {
        if let Some(point) = points.get_mut(number) {
            point.x += dx;
            point.y += dy;
        }
    }
    points
}

/// The points selected after `pressed` is pressed: with `toggle` (⌘) it
/// joins or leaves the others, else it is alone, unless it is one of them
/// already (so dragging it moves them all).
fn pressed_points(selected: &[usize], pressed: usize, toggle: bool) -> Vec<usize> {
    if !selected.contains(&pressed) {
        let mut points = if toggle {
            selected.to_vec()
        } else {
            Vec::new()
        };
        points.push(pressed);
        return points;
    }
    let mut points = selected.to_vec();
    if toggle {
        points.retain(|number| *number != pressed);
    }
    points
}

impl Controller {
    /// The one selected element, if it is a line: its number, the line and
    /// its selected points.
    pub(crate) fn selected_line(&self) -> Option<(usize, &Line, Vec<usize>)> {
        let [index] = self.editor.selected[..] else {
            return None;
        };
        let Element::Line(line) = self.editor_slide()?.elements.get(index)? else {
            return None;
        };
        let count = line.points().len();
        let points = match &self.editor.line_points {
            (of, points) if *of == index => points
                .iter()
                .copied()
                .filter(|number| *number < count)
                .collect(),
            _ => Vec::new(),
        };
        Some((index, line, points))
    }

    /// Point `number` of line `index` was pressed, with ⌘ held (`toggle`)
    /// or not.
    pub fn editor_select_line_point(&mut self, index: usize, number: usize, toggle: bool) {
        let selected = self
            .selected_line()
            .map(|(_, _, points)| points)
            .unwrap_or_default();
        self.editor.line_points = (index, pressed_points(&selected, number, toggle));
        self.show_editor_elements();
    }

    /// No point is selected any more.
    pub fn editor_unselect_line_points(&mut self) {
        self.editor.line_points.1.clear();
        self.show_editor_elements();
    }

    /// The selected line `index` was clicked at (`x`, `y`) on the slide: it
    /// gets a point there, selected, to drag.
    pub fn editor_add_line_point(&mut self, index: usize, x: i32, y: i32) {
        if let Some(Element::Line(line)) = self.editor_element_mut(index) {
            let number = line.add_point(LinePoint { x, y });
            self.editor.line_points = (index, vec![number]);
            self.editor_slide_changed(true);
        }
    }

    /// Deletes the selected points of the selected line. False if none are
    /// selected, or if too few would be left for a line: then the whole
    /// line is to be deleted.
    pub(crate) fn delete_line_points(&mut self) -> bool {
        let Some((index, _, selected)) = self.selected_line() else {
            return false;
        };
        self.editor.line_points.1.clear();
        if selected.is_empty() {
            return false;
        }
        let removed = match self.editor_element_mut(index) {
            Some(Element::Line(line)) => line.remove_points(&selected),
            _ => false,
        };
        if removed {
            self.editor_slide_changed(true);
        }
        removed
    }

    /// An arrow key moves the selected points by `dx` and `dy`. False if
    /// none are selected.
    pub(crate) fn nudge_line_points(&mut self, dx: i32, dy: i32) -> bool {
        let Some((index, line, selected)) = self.selected_line() else {
            return false;
        };
        if selected.is_empty() {
            return false;
        }
        let points = moved(&line.points(), &selected, dx, dy);
        if let Some(Element::Line(line)) = self.editor_element_mut(index) {
            line.set_points(&points);
            self.editor_slide_changed(true);
        }
        true
    }

    /// Point `number` of line `index` is being dragged to (`x`, `y`) on the
    /// slide, and the other selected points with it. With `steps` (Shift
    /// held) an end dragged alone turns in steps of [`ANGLE_STEP`];
    /// otherwise the point snaps, unless `free` (⌘ held). Saved when the
    /// drag ends.
    pub fn editor_move_line_point(
        &mut self,
        index: usize,
        number: usize,
        (x, y): (i32, i32),
        steps: bool,
        free: bool,
    ) {
        let Some((selected_index, line, mut moving)) = self.selected_line() else {
            return;
        };
        let points = line.points();
        if selected_index != index || number >= points.len() {
            return;
        }
        if !moving.contains(&number) {
            moving = vec![number];
        }
        let from = points[number];
        let mut to = LinePoint { x, y };
        let last = points.len() - 1;
        let mut guides = Vec::new();
        if steps && moving.len() == 1 && (number == 0 || number == last) {
            let neighbor = if number == 0 { 1 } else { last - 1 };
            to = at_angle_step(points[neighbor], to);
        } else if !free && let Some((mut targets, distance)) = self.snap_targets(&[index]) {
            // The points that stay too: that makes the line level.
            for (other, point) in points.iter().enumerate() {
                if !moving.contains(&other) {
                    targets.add(place_of(*point));
                }
            }
            let ((shift_x, shift_y), found) = snapping::snap_move(place_of(to), &targets, distance);
            to = LinePoint {
                x: to.x + shift_x,
                y: to.y + shift_y,
            };
            guides = found;
        }
        self.show_guides(&guides);
        if from == to {
            return;
        }
        let points = moved(&points, &moving, to.x - from.x, to.y - from.y);
        self.bend_step(index);
        if let Some(Element::Line(line)) = self.editor_element_mut(index) {
            line.set_points(&points);
        }
        self.editor_slide_changed(false);
    }

    /// Tells the toolbar which points are selected.
    pub(crate) fn show_line_points(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let looks = ui.global::<Looks>();
        let (selected, count) = self.selected_line().map_or((0, 0), |(_, line, points)| {
            (points.len(), line.points().len())
        });
        looks.set_points_selected(selected > 0);
        // Without two points left, the whole line goes.
        looks.set_deleted_points(match selected {
            0 => "".into(),
            _ if count < selected + 2 => "".into(),
            1 => "point".into(),
            several => format!("{several} points").into(),
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/line_points.rs"]
mod tests;
