//! Turning elements.

use crate::controller::Controller;

/// How close (in degrees) a turn dragged with the handle comes to a right
/// angle before it snaps to it (ADR-0005).
const RIGHT_ANGLE_SNAP: f32 = 4.0;

/// A turn dragged with the handle to `degrees`, in whole degrees from 0 to
/// 359: in 15° steps with `steps` (Shift held), otherwise snapped to a
/// right angle when within [`RIGHT_ANGLE_SNAP`] of one.
fn handle_rotation(degrees: f32, steps: bool) -> i32 {
    let turned = if steps {
        (degrees / 15.0).round() * 15.0
    } else {
        let right_angle = (degrees / 90.0).round() * 90.0;
        if (degrees - right_angle).abs() <= RIGHT_ANGLE_SNAP {
            right_angle
        } else {
            degrees.round()
        }
    };
    model::normalized_rotation(turned as i32)
}

impl Controller {
    /// The turn handle of element `index` is being dragged to `degrees`
    /// clockwise (ADR-0005): in 15° steps with `steps` (Shift held),
    /// otherwise snapping to right angles. Saved when the drag ends.
    pub fn editor_rotate_element(&mut self, index: usize, degrees: f32, steps: bool) {
        let rotation = handle_rotation(degrees, steps);
        self.drag_step(&[index]);
        if let Some(element) = self.editor_element_mut(index)
            && element.can_turn()
            && element.frame().rotation != rotation
        {
            element.frame_mut().rotation = rotation;
            self.editor_slide_changed(false);
            self.show_size_fields();
        }
    }

    /// The Angle field was typed in (applied on Enter or when left):
    /// every selected element (but sounds and lines) turns to it. Something that
    /// isn't a number puts the old value back.
    pub fn editor_set_rotation_text(&mut self, text: &str) {
        let text = text.trim().trim_end_matches('°').trim();
        match text.parse::<i32>() {
            Ok(degrees) => self.set_rotation(|_| degrees),
            Err(_) => self.show_size_fields(),
        }
    }

    /// The Angle field's arrows: a degree more or less.
    pub fn editor_step_rotation(&mut self, step: i32) {
        self.set_rotation(|current| current + step);
    }

    /// Turns every selected element but sounds and lines to `rotation(current)`
    /// degrees, and saves.
    fn set_rotation(&mut self, rotation: impl Fn(i32) -> i32) {
        let selected = self.editor.selected.clone();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                let Some(element) = slide.elements.get_mut(index) else {
                    continue;
                };
                if !element.can_turn() {
                    continue;
                }
                let frame = element.frame_mut();
                let turned = model::normalized_rotation(rotation(frame.rotation));
                if frame.rotation != turned {
                    frame.rotation = turned;
                    changed = true;
                }
            }
        }
        if changed {
            self.editor_slide_changed(true);
        }
        self.show_size_fields();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/rotating.rs"]
mod tests;
