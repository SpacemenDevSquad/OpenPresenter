//! Lines: their points, arrowheads and what the editor shows of them
//! (ADR-0005).

use crate::controller::Controller;
use crate::controller::editor::snapping;
use crate::controller::editor::text_style::common;
use crate::ui::{EditorElement, LinePiece, Looks, PointPlace};
use model::{Element, Frame, Line, LinePoint};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// Straight pieces between two points of a curved line, to click it by.
const PIECES: usize = 12;

/// How far apart the angles are that a line's end turns through while Shift
/// is held, in degrees.
const ANGLE_STEP: f32 = 15.0;

/// What the window shows of one line. Rows are changed in place, so the
/// piece or point being dragged isn't made anew under the mouse.
#[derive(Default)]
pub(crate) struct LineRows {
    pieces: Rc<VecModel<LinePiece>>,
    points: Rc<VecModel<PointPlace>>,
}

impl LineRows {
    /// Fills in what is special about `line` in the editor's `row`.
    pub(crate) fn show(&self, line: &Line, row: &mut EditorElement) {
        let pieces = line.curve(PIECES).windows(2).map(piece).collect();
        let points = line
            .points()
            .iter()
            .map(|point| PointPlace {
                x: point.x,
                y: point.y,
            })
            .collect();
        update(&self.pieces, pieces);
        update(&self.points, points);
        row.pieces = ModelRc::from(self.pieces.clone());
        row.points = ModelRc::from(self.points.clone());
        row.stroke_width = line.stroke_width as i32;
    }
}

/// The straight piece between two places on a line.
fn piece(ends: &[(f32, f32)]) -> LinePiece {
    let (from, to) = (ends[0], ends[1]);
    let (along_x, along_y) = (to.0 - from.0, to.1 - from.1);
    LinePiece {
        x: (from.0 + to.0) / 2.0,
        y: (from.1 + to.1) / 2.0,
        length: along_x.hypot(along_y),
        angle: along_y.atan2(along_x).to_degrees(),
    }
}

/// Puts `rows` in `model`, in place when the count is unchanged.
fn update<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (index, row) in rows.into_iter().enumerate() {
        if model.row_data(index).as_ref() != Some(&row) {
            model.set_row_data(index, row);
        }
    }
}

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

impl Controller {
    /// The selected line `index` was clicked at (`x`, `y`) on the slide: it
    /// gets a point there, to drag.
    pub fn editor_add_line_point(&mut self, index: usize, x: i32, y: i32) {
        if let Some(Element::Line(line)) = self.editor_element_mut(index) {
            line.add_point(LinePoint { x, y });
            self.editor_slide_changed(true);
        }
    }

    /// Point `number` of line `index` was double-clicked: it goes. The ends
    /// stay.
    pub fn editor_remove_line_point(&mut self, index: usize, number: usize) {
        if let Some(Element::Line(line)) = self.editor_element_mut(index) {
            line.remove_point(number);
            self.editor_slide_changed(true);
        }
    }

    /// Point `number` of line `index` is being dragged to (`x`, `y`) on the
    /// slide. With `steps` (Shift held) an end turns in steps of
    /// [`ANGLE_STEP`]; otherwise the point snaps, unless `free` (⌘ held).
    /// Saved when the drag ends.
    pub fn editor_move_line_point(
        &mut self,
        index: usize,
        number: usize,
        (x, y): (i32, i32),
        steps: bool,
        free: bool,
    ) {
        let Some(Element::Line(line)) = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(index))
        else {
            return;
        };
        let mut points = line.points();
        if number >= points.len() {
            return;
        }
        let mut to = LinePoint { x, y };
        let last = points.len() - 1;
        let mut guides = Vec::new();
        if steps && (number == 0 || number == last) {
            let neighbor = if number == 0 { 1 } else { last - 1 };
            to = at_angle_step(points[neighbor], to);
        } else if !free && let Some((mut targets, distance)) = self.snap_targets(&[index]) {
            // The line's other points too: that makes it level.
            for (other, point) in points.iter().enumerate() {
                if other != number {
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
        if points[number] == to {
            return;
        }
        points[number] = to;
        self.bend_step(index);
        if let Some(Element::Line(line)) = self.editor_element_mut(index) {
            line.set_points(&points);
        }
        self.editor_slide_changed(false);
    }

    /// Arrowheads on the selected lines: none (0), at the start (1), at the
    /// end (2) or both (3).
    pub fn editor_set_arrows(&mut self, arrows: i32) {
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for index in selected {
            if let Some(Element::Line(line)) = slide.elements.get_mut(index) {
                line.start_arrow = arrows & 1 != 0;
                line.end_arrow = arrows & 2 != 0;
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }

    /// Shows the LINE section for `selected`, and adds what differs to
    /// `mixed`.
    pub(crate) fn show_lines(&self, selected: &[(usize, &Element)], mixed: &mut Vec<&str>) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let looks = ui.global::<Looks>();
        let arrows: Vec<i32> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::Line(line) => {
                    Some(i32::from(line.start_arrow) + 2 * i32::from(line.end_arrow))
                }
                _ => None,
            })
            .collect();
        let only_lines = !arrows.is_empty() && arrows.len() == selected.len();
        looks.set_background_shown(!only_lines);
        looks.set_line_shown(only_lines);
        if only_lines {
            let arrows = common(arrows.into_iter());
            if arrows.is_none() {
                mixed.push("arrows");
            }
            looks.set_arrows_index(arrows.unwrap_or(-1));
        }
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

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/lines.rs"]
mod tests;
