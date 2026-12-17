//! Resizing elements, by their handles or by typing a size.

use crate::controller::Controller;
use crate::controller::editor::state::ShapeSize;
use crate::controller::editor::text_style::common;
use crate::controller::editor::{dragging, snapping};
use crate::ui::Editor;
use model::Element;
use slint::ComponentHandle;

/// The smallest an element can be resized to, in slide pixels.
const MIN_ELEMENT_SIZE: i32 = 20;

/// An element's frame for snapping: an icon's frame, which is always the
/// same size (ADR-0012, ADR-0013); the upright box around a turned element
/// (ADR-0005).
pub(crate) fn snapped_frame(element: &Element) -> model::Frame {
    if element.is_icon() {
        element.shown_frame()
    } else {
        element.frame().bounds()
    }
}

/// Whether `element` is drawn without corners (a circle, triangle, star or
/// heart, or a line), so the Corners field doesn't apply to it.
pub(crate) fn has_no_corners(element: &Element) -> bool {
    matches!(
        element,
        Element::Ellipse(_) | Element::Shape(_) | Element::Line(_)
    )
}

/// What a size typed into the size field applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SizeTarget {
    /// Selected text (box, bytes) while typing in that box.
    Text(usize, std::ops::Range<usize>),
    /// The whole of these text boxes.
    Boxes(Vec<usize>),
}

impl Controller {
    /// An element is being resized by a handle (only shown when one
    /// element is selected) to `proposed` (`x`, `y`, `width`, `height`).
    ///
    /// With `keep_aspect` (Shift held), the element keeps the shape it had
    /// when the drag started. `edges` says which edges the handle moves
    /// (1 left, 2 right, 4 top, 8 bottom).
    pub fn editor_resize_element(
        &mut self,
        index: usize,
        proposed: (i32, i32, i32, i32),
        keep_aspect: bool,
        edges: i32,
        free: bool,
    ) {
        let (x, y, width, height) = proposed;
        self.drag_step(&[index]);
        let start = self.drag_start_frame(index);
        let locked = self.size_locked();
        // A turned element's sides aren't upright: they don't snap.
        let turned = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(index))
            .is_some_and(|element| element.frame().is_rotated());
        // The edges being dragged snap (ADR-0006), unless ⌘ is held.
        let mut guides = Vec::new();
        let (x, y, width, height) = match self
            .snap_targets(&[index])
            .filter(|_| !free && !turned && width > 0 && height > 0)
        {
            Some((targets, distance)) => {
                let proposed = model::Frame {
                    x,
                    y,
                    width: width as u32,
                    height: height as u32,
                    rotation: 0,
                };
                let (snapped, found) = snapping::snap_resize(proposed, edges, &targets, distance);
                guides = found;
                (
                    snapped.x,
                    snapped.y,
                    snapped.width as i32,
                    snapped.height as i32,
                )
            }
            None => (x, y, width, height),
        };
        self.show_guides(&guides);
        if let Some(element) = self.editor_element_mut(index) {
            // The Size lock works like a held Shift for pictures and shapes
            // (text boxes have no Size section, so no lock).
            let keep_aspect = keep_aspect || (locked && !matches!(element, Element::Text(_)));
            let frame = element.frame_mut();
            let (x, y, width, height) = match start.filter(|_| keep_aspect) {
                Some(start) => dragging::keep_aspect(
                    start,
                    *frame,
                    (x, y, width, height),
                    dragging::Edges::from_bits(edges),
                ),
                None => (x, y, width, height),
            };
            (frame.x, frame.width) = clamp_edge(frame.x, frame.width, x, width);
            (frame.y, frame.height) = clamp_edge(frame.y, frame.height, y, height);
            // Turned (ADR-0005): the handle works along the element's own
            // sides; the side opposite it stays where it was on screen.
            if turned {
                let start = start.unwrap_or(*frame);
                (frame.x, frame.y) = dragging::turned_resize_origin(
                    start,
                    frame.width as i32,
                    frame.height as i32,
                    dragging::Edges::from_bits(edges),
                );
            }
            self.editor_slide_changed(false);
            self.show_size_fields();
        }
    }

    /// A picture's or rectangle's width (`side` 0) or height (1) was typed
    /// (applied on Enter or when the field is left). Anything that isn't a
    /// size puts the field back.
    pub fn editor_set_element_size_text(&mut self, side: i32, text: &str) {
        match text.trim().parse::<i32>() {
            Ok(size) if size > 0 => self.set_element_size(side, |_| size),
            _ => self.show_editor_toolbar(),
        }
    }

    /// A size field's arrows: one slide pixel smaller or larger.
    pub fn editor_step_element_size(&mut self, side: i32, step: i32) {
        self.set_element_size(side, |current| (current + step).max(1));
    }

    /// Sets the width (`side` 0) or height (1) of every selected picture,
    /// rectangle and circle to `size(current)`. With the lock on, the
    /// other side follows, so each keeps its shape. The top-left corner
    /// stays put.
    fn set_element_size(&mut self, side: i32, size: impl Fn(i32) -> i32) {
        let locked = self.size_locked();
        let selected = self.editor.selected.clone();
        let mut shape_sizes = std::mem::take(&mut self.editor.shape_sizes);
        let Some(slide) = self.editor_slide_mut() else {
            self.editor.shape_sizes = shape_sizes;
            return;
        };
        let mut changed = false;
        for index in selected {
            let Some(element) = slide.elements.get_mut(index) else {
                continue;
            };
            if matches!(element, Element::Text(_) | Element::Line(_)) {
                continue;
            }
            let frame = element.frame_mut();
            let current = (frame.width, frame.height);
            // Resized some other way since (or never set here): the lock
            // takes the shape it has now.
            let shape = shape_sizes
                .get(&index)
                .filter(|known| known.last == current)
                .map_or(current, |known| known.shape);
            let (width, height) = resized(current, shape, side, &size, locked);
            shape_sizes.insert(
                index,
                ShapeSize {
                    shape: if locked { shape } else { (width, height) },
                    last: (width, height),
                },
            );
            if (width, height) != current {
                (frame.width, frame.height) = (width, height);
                changed = true;
            }
        }
        self.editor.shape_sizes = shape_sizes;
        if changed {
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// Shows the Size section and its Width and Height for the selection:
    /// only for pictures and shapes (text boxes size themselves on the
    /// slide, and lines have points). Also called on every step of a resize, so the fields follow
    /// the mouse; it only reads the selected frames.
    pub(crate) fn show_size_fields(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let selected = self.selected_elements();
        let shapes: Vec<model::Frame> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::Text(_) | Element::Line(_) => None,
                _ => Some(*element.frame()),
            })
            .collect();
        let size_shown = !selected.is_empty() && shapes.len() == selected.len();
        editor.set_size_shown(size_shown);
        // The Angle field (ADR-0005): every selected element but
        // sounds and lines.
        let turnable: Vec<i32> = selected
            .iter()
            .filter(|(_, element)| element.can_turn())
            .map(|(_, element)| element.frame().rotation)
            .collect();
        editor.set_rotation_shown(!turnable.is_empty());
        editor.set_rotation_text(
            common(turnable.iter().copied())
                .map(|degrees| degrees.to_string())
                .unwrap_or_default()
                .into(),
        );
        if size_shown {
            // Empty shows the field's "Multiple" hint.
            let text = |size: Option<u32>| size.map(|size| size.to_string()).unwrap_or_default();
            editor.set_element_width_text(
                text(common(shapes.iter().map(|frame| frame.width))).into(),
            );
            editor.set_element_height_text(
                text(common(shapes.iter().map(|frame| frame.height))).into(),
            );
        }
    }

    /// True while the Size section's lock is on (it is on by default).
    fn size_locked(&self) -> bool {
        self.ui
            .upgrade()
            .is_none_or(|ui| ui.global::<Editor>().get_size_locked())
    }
}

/// An element's new width and height when its width (`side` 0) or height
/// (1) becomes `size(current)`; with `locked`, the other side follows to
/// keep the proportions of `shape`. Never smaller than 1.
fn resized(
    (width, height): (u32, u32),
    (shape_width, shape_height): (u32, u32),
    side: i32,
    size: impl Fn(i32) -> i32,
    locked: bool,
) -> (u32, u32) {
    let (shape_width, shape_height) = (shape_width.max(1), shape_height.max(1));
    let follow = |new: u32, from: u32, to: u32| {
        ((u64::from(new) * u64::from(to) + u64::from(from) / 2) / u64::from(from)).max(1) as u32
    };
    if side == 0 {
        let new = size(width as i32).max(1) as u32;
        (
            new,
            if locked {
                follow(new, shape_width, shape_height)
            } else {
                height
            },
        )
    } else {
        let new = size(height as i32).max(1) as u32;
        (
            if locked {
                follow(new, shape_height, shape_width)
            } else {
                width
            },
            new,
        )
    }
}

/// One edge pair of an element being resized: the new start and length,
/// kept at least [`MIN_ELEMENT_SIZE`]. When the start edge was dragged, the
/// far edge stays where it was.
fn clamp_edge(old_start: i32, old_length: u32, start: i32, length: i32) -> (i32, u32) {
    if length >= MIN_ELEMENT_SIZE {
        return (start, length as u32);
    }
    let start = if start == old_start {
        start
    } else {
        old_start + old_length as i32 - MIN_ELEMENT_SIZE
    };
    (start, MIN_ELEMENT_SIZE as u32)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/resizing.rs"]
mod tests;
