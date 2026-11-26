//! Cropping pictures, videos and live pictures (ADR-0077).
//!
//! The CROP section has Top, Bottom, Left and Right, in percent of the
//! whole picture, and a Crop button. Crop (or a double-click on the
//! element) turns on crop mode: its edges get crop handles, and the whole
//! picture shows faintly around it, so you see what you cut. Dragging an
//! edge cuts more or less from that side. Cropping shrinks the box and the
//! picture stays where it is. Esc, Done, or selecting something else ends
//! crop mode.

use super::super::Controller;
use crate::Editor;
use crate::previews::{self, Purpose};
use model::Crop;
use slint::ComponentHandle;

/// The crop's sides as the editor numbers them: 0 top, 1 bottom, 2 left,
/// 3 right.
fn side_mut(crop: &mut Crop, side: i32) -> Option<&mut u32> {
    match side {
        0 => Some(&mut crop.top),
        1 => Some(&mut crop.bottom),
        2 => Some(&mut crop.left),
        3 => Some(&mut crop.right),
        _ => None,
    }
}

/// A crop side as the CROP section shows it: percent, with up to two
/// decimals ("10", "12.5").
pub(super) fn percent_text(value: u32) -> String {
    let text = format!("{:.2}", f64::from(value) / 100.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// What was typed in a crop field, in the crop's units; `None` if it isn't
/// a number from 0 to 100 ("%" may follow).
fn parse_percent(text: &str) -> Option<u32> {
    let number: f64 = text.trim().trim_end_matches('%').trim().parse().ok()?;
    (0.0..=100.0)
        .contains(&number)
        .then(|| (number * 100.0).round() as u32)
}

impl Controller {
    /// The selected elements that can be cropped (all of the selection,
    /// or none), with their places.
    fn croppable(&self) -> Vec<(usize, Crop)> {
        let selected = self.selected_elements();
        let crops: Vec<(usize, Crop)> = selected
            .iter()
            .filter_map(|(index, element)| Some((*index, element.crop()?)))
            .collect();
        if crops.len() == selected.len() {
            crops
        } else {
            Vec::new()
        }
    }

    /// Shows the CROP section for the selection (the first one's crop
    /// when several are selected: a change sets them all), and the crop
    /// mode's picture.
    pub(super) fn show_crop_section(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let crops = self.croppable();
        editor.set_crop_shown(!crops.is_empty());
        if let Some((_, crop)) = crops.first() {
            editor.set_crop_top_text(percent_text(crop.top).into());
            editor.set_crop_bottom_text(percent_text(crop.bottom).into());
            editor.set_crop_left_text(percent_text(crop.left).into());
            editor.set_crop_right_text(percent_text(crop.right).into());
        }
        // Crop mode ends once something else is selected (or the slide
        // changes).
        if let Some(index) = self.editor.cropping.get()
            && (self.editor.selected != [index] || !crops.iter().any(|(at, _)| *at == index))
        {
            self.editor.cropping.set(None);
            *self.editor.crop_whole.borrow_mut() = None;
        }
        editor.set_cropping(self.editor.cropping.get().map_or(-1, |index| index as i32));
        self.show_crop_whole();
    }

    /// Crop mode: where the whole picture goes (it shows faintly around
    /// the element), in slide pixels, upright about its center.
    fn show_crop_whole(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let element = self
            .editor
            .cropping
            .get()
            .and_then(|index| self.editor_slide()?.elements.get(index));
        let Some((element, crop)) = element.and_then(|element| Some((element, element.crop()?)))
        else {
            editor.set_has_crop_whole(false);
            return;
        };
        let frame = *element.frame();
        let [x, y, width, height] = crop.whole(frame);
        // The whole picture's center, turned with the element about the
        // element's center (ADR-0060).
        let (center_x, center_y) = (
            f64::from(frame.x) + f64::from(frame.width) / 2.0,
            f64::from(frame.y) + f64::from(frame.height) / 2.0,
        );
        let (offset_x, offset_y) = (x + width / 2.0 - center_x, y + height / 2.0 - center_y);
        let (sin, cos) = f64::from(frame.rotation).to_radians().sin_cos();
        let whole_x = center_x + offset_x * cos - offset_y * sin;
        let whole_y = center_y + offset_x * sin + offset_y * cos;
        editor.set_crop_whole_x((whole_x - width / 2.0) as f32);
        editor.set_crop_whole_y((whole_y - height / 2.0) as f32);
        editor.set_crop_whole_width(width as f32);
        editor.set_crop_whole_height(height as f32);
        editor.set_crop_whole_rotation(frame.rotation as f32);
        editor.set_has_crop_whole(self.editor.crop_whole.borrow().is_some());
        if let Some(image) = self.editor.crop_whole.borrow().as_ref() {
            editor.set_crop_whole(image.clone());
        }
    }

    /// The Crop button, or a double-click on a picture, video or live
    /// picture: crop mode turns on for it (or off, if it is on).
    pub fn editor_toggle_crop(&mut self, index: i32) {
        let index = usize::try_from(index)
            .ok()
            .or_else(|| match self.editor.selected[..] {
                [index] => Some(index),
                _ => None,
            });
        let Some(index) = index else {
            return;
        };
        if self.editor.cropping.get() == Some(index) {
            self.editor_stop_cropping();
            return;
        }
        let Some(element) = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(index))
        else {
            return;
        };
        if element.crop().is_none() {
            return;
        }
        self.end_typing();
        self.editor.selected = vec![index];
        self.editor.cropping.set(Some(index));
        *self.editor.crop_whole.borrow_mut() = None;
        self.request_crop_whole(index);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Esc, Done, or another selection: crop mode ends.
    pub fn editor_stop_cropping(&mut self) {
        if self.editor.cropping.take().is_some() {
            *self.editor.crop_whole.borrow_mut() = None;
            self.show_editor_toolbar();
        }
    }

    /// Draws element `index` whole (uncropped) for crop mode.
    fn request_crop_whole(&mut self, index: usize) {
        let Some(slide) = self.editor_slide().cloned() else {
            return;
        };
        let Some(mut element) = slide.elements.get(index).cloned() else {
            return;
        };
        let Some(crop) = element.crop() else {
            return;
        };
        let [x, y, width, height] = crop.whole(*element.frame());
        element.set_crop(Crop::NONE);
        *element.frame_mut() = model::Frame {
            x: x.round() as i32,
            y: y.round() as i32,
            width: (width.round() as u32).max(1),
            height: (height.round() as u32).max(1),
            rotation: 0,
        };
        let (canvas_width, _) = self.editor.canvas;
        let slide_size = self.editor_slide_size();
        let scale = canvas_width as f32 / slide_size.width.max(1) as f32;
        // Large enough to look right, never huge (a deep crop of a big box).
        let pixels = |length: u32| ((length as f32 * scale).ceil() as u32).clamp(1, 4096);
        self.editor.crop_serial += 1;
        self.previews.request(previews::Job {
            purpose: Purpose::CropWhole {
                serial: self.editor.crop_serial,
            },
            slide: model::Slide {
                elements: vec![element.clone()],
                ..model::Slide::default()
            },
            slide_size,
            caret_box: None,
            width: pixels(element.frame().width),
            height: pixels(element.frame().height),
        });
    }

    /// The whole picture for crop mode was drawn.
    pub(in crate::controller) fn crop_whole_drawn(
        &mut self,
        serial: u64,
        image: &slide_render::RenderedSlide,
    ) {
        if serial == self.editor.crop_serial && self.editor.cropping.get().is_some() {
            *self.editor.crop_whole.borrow_mut() = Some(super::super::to_slint_image(image));
            self.show_crop_whole();
        }
    }

    /// A crop handle of element `index` was dragged by (`dx`, `dy`) slide
    /// pixels along its own sides: the `edges` it sits on (1 left, 2
    /// right, 4 top, 8 bottom) cut more or less. Saved when let go.
    pub fn editor_crop_drag(&mut self, index: usize, edges: i32, dx: i32, dy: i32) {
        let Some(element) = self.editor_element_mut(index) else {
            return;
        };
        let Some(mut crop) = element.crop() else {
            return;
        };
        let [_, _, width, height] = crop.whole(*element.frame());
        let step = |pixels: i32, whole: f64| (f64::from(pixels) / whole * 10_000.0).round() as i64;
        let moved = |value: u32, by: i64| (i64::from(value) + by).clamp(0, 10_000) as u32;
        if edges & 1 != 0 {
            crop.left = moved(crop.left, step(dx, width));
        }
        if edges & 2 != 0 {
            crop.right = moved(crop.right, -step(dx, width));
        }
        if edges & 4 != 0 {
            crop.top = moved(crop.top, step(dy, height));
        }
        if edges & 8 != 0 {
            crop.bottom = moved(crop.bottom, -step(dy, height));
        }
        element.set_crop(crop);
        self.editor_slide_changed(false);
        self.show_crop_section();
        self.show_size_fields();
    }

    /// Element `index` in crop mode was dragged by its middle by (`dx`,
    /// `dy`) slide pixels along its own sides: the crop moves over the
    /// picture that much, but never past its edges. Saved when let go.
    pub fn editor_crop_pan(&mut self, index: usize, dx: i32, dy: i32) {
        let Some(element) = self.editor_element_mut(index) else {
            return;
        };
        let Some(crop) = element.crop() else {
            return;
        };
        let [_, _, width, height] = crop.whole(*element.frame());
        let panned = pan(crop, dx, dy, width, height);
        if panned == crop {
            return;
        }
        element.set_crop(panned);
        self.editor_slide_changed(false);
        self.show_crop_section();
        self.show_size_fields();
    }

    /// A crop field was typed in (0 top, 1 bottom, 2 left, 3 right):
    /// every selected element is cropped that much on that side.
    pub fn editor_set_crop_text(&mut self, side: i32, text: &str) {
        let Some(value) = parse_percent(text) else {
            self.show_crop_section();
            return;
        };
        self.change_crops(|crop| {
            if let Some(current) = side_mut(crop, side) {
                *current = value;
            }
        });
    }

    /// A crop field's arrows: 1% more or less.
    pub fn editor_step_crop(&mut self, side: i32, step: i32) {
        self.change_crops(|crop| {
            if let Some(current) = side_mut(crop, side) {
                *current = (i64::from(*current) + i64::from(step) * 100).clamp(0, 10_000) as u32;
            }
        });
    }

    /// Crops every selected croppable element with `change`, and keeps the
    /// change if anything changed.
    fn change_crops(&mut self, change: impl Fn(&mut Crop)) {
        let indices: Vec<usize> = self
            .croppable()
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in indices {
                let Some(element) = slide.elements.get_mut(index) else {
                    continue;
                };
                let Some(mut crop) = element.crop() else {
                    continue;
                };
                let before = crop;
                change(&mut crop);
                if crop.clamped() != before {
                    element.set_crop(crop);
                    changed = true;
                }
            }
        }
        if changed {
            self.editor_slide_changed(true);
            self.show_editor_selection();
        }
        self.show_editor_toolbar();
    }
}

/// `crop` moved by (`dx`, `dy`) pixels of a whole picture `width` x
/// `height`: what it cuts off one side it cuts less off the other, and it
/// stops at the picture's edges.
fn pan(crop: Crop, dx: i32, dy: i32, width: f64, height: f64) -> Crop {
    let step = |pixels: i32, whole: f64| (f64::from(pixels) / whole * 10_000.0).round() as i64;
    let x = step(dx, width).clamp(-i64::from(crop.left), i64::from(crop.right));
    let y = step(dy, height).clamp(-i64::from(crop.top), i64::from(crop.bottom));
    Crop {
        left: (i64::from(crop.left) + x) as u32,
        right: (i64::from(crop.right) - x) as u32,
        top: (i64::from(crop.top) + y) as u32,
        bottom: (i64::from(crop.bottom) - y) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panning_moves_the_crop_but_never_past_the_picture() {
        let crop = Crop {
            left: 1000,
            right: 3000,
            top: 0,
            bottom: 2000,
        };
        // 100 px of a 1000-px picture to the right: 10% more off the left.
        let moved = pan(crop, 100, 0, 1000.0, 1000.0);
        assert_eq!((moved.left, moved.right), (2000, 2000));
        // Far to the left: stops at the picture's left edge.
        let moved = pan(crop, -5000, 0, 1000.0, 1000.0);
        assert_eq!((moved.left, moved.right), (0, 4000));
        // Up past the top: nothing to move into.
        let moved = pan(crop, 0, -50, 1000.0, 1000.0);
        assert_eq!((moved.top, moved.bottom), (0, 2000));
        // Down: the bottom gives what the top takes.
        let moved = pan(crop, 0, 500, 1000.0, 1000.0);
        assert_eq!((moved.top, moved.bottom), (2000, 0));
    }

    #[test]
    fn crop_fields_read_and_show_percent() {
        assert_eq!(percent_text(1000), "10");
        assert_eq!(percent_text(1250), "12.5");
        assert_eq!(percent_text(0), "0");
        assert_eq!(parse_percent("12.5"), Some(1250));
        assert_eq!(parse_percent(" 10 % "), Some(1000));
        assert_eq!(parse_percent("101"), None);
        assert_eq!(parse_percent("-1"), None);
        assert_eq!(parse_percent("abc"), None);
    }
}
