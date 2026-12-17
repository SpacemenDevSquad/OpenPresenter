//! Lines: their arrowheads, and what the editor shows of them (ADR-0005).

use crate::controller::Controller;
use crate::controller::editor::text_style::common;
use crate::ui::{EditorElement, LinePiece, Looks, PointPlace};
use model::{Element, Line};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// Straight pieces between two points of a curved line, to click it by.
const PIECES: usize = 12;

/// What the window shows of one line. Rows are changed in place, so the
/// piece or point being dragged isn't made anew under the mouse.
#[derive(Default)]
pub(crate) struct LineRows {
    pieces: Rc<VecModel<LinePiece>>,
    points: Rc<VecModel<PointPlace>>,
}

impl LineRows {
    /// Fills in what is special about `line`, whose points `selected` are
    /// selected, in the editor's `row`.
    pub(crate) fn show(&self, line: &Line, selected: &[usize], row: &mut EditorElement) {
        let pieces = line.curve(PIECES).windows(2).map(piece).collect();
        let points = line
            .points()
            .iter()
            .enumerate()
            .map(|(number, point)| PointPlace {
                x: point.x,
                y: point.y,
                selected: selected.contains(&number),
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

impl Controller {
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

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/lines.rs"]
mod tests;
