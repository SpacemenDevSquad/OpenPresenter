//! Moving elements, with guides to snap to.

use crate::controller::Controller;
use crate::controller::editor::resizing::snapped_frame;
use crate::controller::editor::snapping;
use crate::ui::Editor;
use slint::ComponentHandle;

impl Controller {
    /// An element is being dragged to (`x`, `y`): where the mouse alone
    /// puts it. Every selected element moves by the same amount, then they
    /// snap together, unless `free` (⌘ held, ADR-0006).
    pub fn editor_move_element(&mut self, index: usize, x: i32, y: i32, free: bool) {
        let Some(frame) = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(index))
        else {
            return;
        };
        let (dx, dy) = (x - frame.frame().x, y - frame.frame().y);
        if dx == 0 && dy == 0 {
            return;
        }
        let mut moving = self.editor.selected.clone();
        if !moving.contains(&index) {
            moving = vec![index];
        }
        // Hidden elements never move (ADR-0005).
        moving.retain(|index| !self.element_hidden(*index));
        if moving.is_empty() {
            return;
        }
        self.drag_step(&moving);
        if let Some(slide) = self.editor_slide_mut() {
            for &index in &moving {
                if let Some(element) = slide.elements.get_mut(index) {
                    let frame = element.frame_mut();
                    frame.x += dx;
                    frame.y += dy;
                }
            }
        }
        // Snap the box around everything moving, as one (ADR-0006).
        let mut guides = Vec::new();
        if !free
            && let Some((targets, distance)) = self.snap_targets(&moving)
            && let Some(slide) = self.editor_slide()
            && let Some(around) = snapping::bounding(
                moving
                    .iter()
                    .filter_map(|index| slide.elements.get(*index).map(snapped_frame)),
            )
        {
            let ((shift_x, shift_y), found) = snapping::snap_move(around, &targets, distance);
            guides = found;
            if (shift_x, shift_y) != (0, 0)
                && let Some(slide) = self.editor_slide_mut()
            {
                for &index in &moving {
                    if let Some(element) = slide.elements.get_mut(index) {
                        let frame = element.frame_mut();
                        frame.x += shift_x;
                        frame.y += shift_y;
                    }
                }
            }
        }
        self.show_guides(&guides);
        self.editor_slide_changed(false);
    }

    /// What dragged elements (`moving`) can snap to (ADR-0006): the slide's
    /// edges and centers and every other element's, and how close counts,
    /// in slide pixels. `None` before the editor knows its size.
    pub(crate) fn snap_targets(&self, moving: &[usize]) -> Option<(snapping::Targets, f32)> {
        let slide = self.editor_slide()?;
        let size = self.editor_slide_size();
        let scale = self
            .ui
            .upgrade()
            .map_or(1.0, |ui| ui.window().scale_factor());
        let shown_width = self.editor.canvas.0 as f32 / scale;
        if shown_width <= 0.0 {
            return None;
        }
        let distance = snapping::SNAP_DISTANCE * size.width as f32 / shown_width;
        // Hidden elements (ADR-0005) aren't there to line up with.
        let others = slide
            .elements
            .iter()
            .enumerate()
            .filter(|(index, element)| !moving.contains(index) && !element.hidden())
            .map(|(_, element)| snapped_frame(element));
        Some((
            snapping::Targets::new(size.width, size.height, others),
            distance,
        ))
    }

    /// Shows snapping guides on the slide (none: hides them).
    pub(crate) fn show_guides(&self, guides: &[snapping::Guide]) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows: Vec<crate::ui::GuideLine> = guides
            .iter()
            .map(|guide| crate::ui::GuideLine {
                vertical: guide.vertical,
                at: guide.at,
                from: guide.from,
                to: guide.to,
            })
            .collect();
        ui.global::<Editor>()
            .set_guides(slint::ModelRc::from(std::rc::Rc::new(
                slint::VecModel::from(rows),
            )));
    }

    /// An arrow key (ADR-0006): the selected elements (or points of a
    /// line) move by `dx`, `dy` slide pixels, without snapping (it is for fine-tuning). Saved, so
    /// each press can be undone.
    pub fn editor_nudge(&mut self, dx: i32, dy: i32) {
        if self.editor.selected.is_empty() || self.editor.typing.is_some() {
            return;
        }
        if self.nudge_line_points(dx, dy) {
            return;
        }
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for index in selected {
            // Hidden elements never move (ADR-0005).
            if let Some(element) = slide.elements.get_mut(index)
                && !element.hidden()
            {
                let frame = element.frame_mut();
                frame.x += dx;
                frame.y += dy;
            }
        }
        self.editor_slide_changed(true);
        self.show_size_fields();
    }
}
