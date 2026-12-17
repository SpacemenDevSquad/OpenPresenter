//! Moving and resizing elements smoothly.
//!
//! Redrawing the whole slide on every mouse move lagged behind the mouse
//! (the owner saw pictures jitter after their frame). Instead, when a drag
//! starts, each dragged element is drawn once on its own (a "sprite") and
//! the slide once without them; the window then moves the sprites with the
//! mouse at no cost. When the drag ends, the slide is drawn whole again
//! and the sprites go once that drawing arrives.

use super::super::Controller;
use crate::controller::show::grid::to_slint_image;
use crate::previews::{self, Purpose};
use model::{Element, Frame, Rectangle};
use slide_render::RenderedSlide;

/// A drag in progress.
#[derive(Debug, Clone)]
pub(crate) struct Drag {
    /// Which drag this is (sprites of older drags are ignored).
    id: u64,
    /// The dragged elements and their frames when the drag started.
    start: Vec<(usize, Frame)>,
}

impl Controller {
    /// A move or resize step on `indices`: starts a drag the first time.
    pub(crate) fn drag_step(&mut self, indices: &[usize]) {
        if self.editor.drag.is_some() {
            return;
        }
        let Some(slide) = self.editor_slide().cloned() else {
            return;
        };
        let start: Vec<(usize, Frame)> = indices
            .iter()
            .filter_map(|index| Some((*index, *slide.elements.get(*index)?.frame())))
            .collect();
        // Each sprite is drawn at the size it shows: an icon's square, not
        // its stored frame (a live sound input's is a picture's, ADR-0013).
        // A shadow reaches past it (its overhang).
        let shown: Vec<(usize, u32, u32)> = indices
            .iter()
            .filter_map(|index| {
                let element = slide.elements.get(*index)?;
                let (frame, around) = (element.shown_frame(), 2 * element.overhang());
                Some((*index, frame.width + around, frame.height + around))
            })
            .collect();
        self.editor.drag_counter += 1;
        let id = self.editor.drag_counter;
        self.editor.drag = Some(Drag {
            id,
            start: start.clone(),
        });
        // Each dragged element drawn alone, at its size on screen.
        let (canvas_width, _) = self.editor.canvas;
        let slide_size = self.editor_slide_size();
        let scale = canvas_width as f32 / slide_size.width.max(1) as f32;
        for (index, width, height) in &shown {
            self.previews.request(previews::Job {
                purpose: Purpose::Sprite {
                    drag: id,
                    index: *index,
                },
                slide: slide.clone(),
                slide_size,
                caret_box: None,
                width: ((*width as f32 * scale).ceil() as u32).max(1),
                height: ((*height as f32 * scale).ceil() as u32).max(1),
            });
        }
        // The slide without them (it doesn't change while they move).
        self.request_editor_image();
    }

    /// A step of dragging one of line `index`'s points. The line changes its
    /// shape with every step, so the window draws it itself.
    pub(crate) fn bend_step(&mut self, index: usize) {
        if self.editor.drag.is_some() {
            return;
        }
        let Some(frame) = self
            .editor_slide()
            .and_then(|slide| Some(*slide.elements.get(index)?.frame()))
        else {
            return;
        };
        self.editor.drag_counter += 1;
        self.editor.drag = Some(Drag {
            id: self.editor.drag_counter,
            start: vec![(index, frame)],
        });
        self.editor.sprites.clear();
        self.editor.bending = Some(index);
        self.request_editor_image();
    }

    /// The drag ended: draws the slide whole again.
    pub(crate) fn drag_end(&mut self) {
        self.editor.drag = None;
    }

    /// The frame a dragged element had when the drag started.
    pub(crate) fn drag_start_frame(&self, index: usize) -> Option<Frame> {
        let drag = self.editor.drag.as_ref()?;
        drag.start
            .iter()
            .find(|(dragged, _)| *dragged == index)
            .map(|(_, frame)| *frame)
    }

    /// The slide to draw for the editor: while dragging, without the
    /// dragged elements (their sprites show them). Each is swapped for an
    /// invisible rectangle, so every other element keeps its number.
    pub(crate) fn slide_to_draw(&self, slide: &model::Slide) -> model::Slide {
        let Some(drag) = &self.editor.drag else {
            return slide.clone();
        };
        let mut drawn = slide.clone();
        for (index, _) in &drag.start {
            if let Some(element) = drawn.elements.get_mut(*index) {
                let mut nothing = Rectangle::new_on(model::SlideSize::default());
                nothing.fill = model::Color::transparent();
                nothing.stroke_width = 0;
                *element = Element::Rectangle(nothing);
            }
        }
        drawn
    }

    /// An element's sprite was drawn.
    pub(crate) fn sprite_drawn(&mut self, drag: u64, index: usize, image: &RenderedSlide) {
        if self
            .editor
            .drag
            .as_ref()
            .is_some_and(|current| current.id == drag)
        {
            self.editor.sprites.insert(index, to_slint_image(image));
            self.show_editor_elements();
        }
    }

    /// The editor's slide was drawn: once no drag is going on, the sprites
    /// aren't needed (the slide shows the elements again).
    pub(crate) fn drop_sprites_after_drag(&mut self) {
        let shown = !self.editor.sprites.is_empty() || self.editor.bending.is_some();
        if self.editor.drag.is_none() && shown {
            self.editor.sprites.clear();
            self.editor.bending = None;
            self.show_editor_elements();
        }
    }
}

/// Which edges a resize handle moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edges {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

impl Edges {
    /// From the window's numbers: 1 left, 2 right, 4 top, 8 bottom.
    pub(crate) fn from_bits(bits: i32) -> Self {
        Self {
            left: bits & 1 != 0,
            right: bits & 2 != 0,
            top: bits & 4 != 0,
            bottom: bits & 8 != 0,
        }
    }
}

/// Where a turned element's box goes (`x`, `y`) at its new `width` and
/// `height`, while a handle moving `edges` resizes it (ADR-0005). The
/// handle works along the element's own sides, so the side or corner
/// opposite it must stay where it was on screen when the drag started
/// (`start`): measured from the start, nothing drifts during a drag. Not
/// turned, this is the usual "the opposite edge stays put".
pub(crate) fn turned_resize_origin(
    start: Frame,
    width: i32,
    height: i32,
    edges: Edges,
) -> (i32, i32) {
    // The point that stays, from the center along the element's own axes:
    // the side opposite a moving one (the middle if neither moves).
    let anchor = |low: bool, high: bool, size: f64| match (low, high) {
        (true, false) => size / 2.0,
        (false, true) => -size / 2.0,
        _ => 0.0,
    };
    let (start_width, start_height) = (f64::from(start.width), f64::from(start.height));
    let (width, height) = (f64::from(width), f64::from(height));
    let radians = f64::from(start.rotation).to_radians();
    let (sin, cos) = (radians.sin(), radians.cos());
    // Turned clockwise on screen (y points down).
    let turn = |(x, y): (f64, f64)| (x * cos - y * sin, x * sin + y * cos);
    let center = (
        f64::from(start.x) + start_width / 2.0,
        f64::from(start.y) + start_height / 2.0,
    );
    let start_anchor = turn((
        anchor(edges.left, edges.right, start_width),
        anchor(edges.top, edges.bottom, start_height),
    ));
    let fixed = (center.0 + start_anchor.0, center.1 + start_anchor.1);
    let new_anchor = turn((
        anchor(edges.left, edges.right, width),
        anchor(edges.top, edges.bottom, height),
    ));
    let new_center = (fixed.0 - new_anchor.0, fixed.1 - new_anchor.1);
    (
        (new_center.0 - width / 2.0).round() as i32,
        (new_center.1 - height / 2.0).round() as i32,
    )
}

/// A frame resized by a handle so it keeps the shape `start` had when the
/// drag started.
///
/// `proposed` (`x`, `y`, `width`, `height`) is where the handle puts the
/// edges it moves: they follow the mouse. A side handle sets one side and
/// the other follows; a corner follows whichever side the mouse has moved
/// further *since the drag started* (measured from the current frame, the
/// choice would flip back and forth as the frame changed, and the
/// picture flickered between two sizes). Edges the handle doesn't move
/// stay where `current` has them.
pub(crate) fn keep_aspect(
    start: Frame,
    current: Frame,
    proposed: (i32, i32, i32, i32),
    edges: Edges,
) -> (i32, i32, i32, i32) {
    let (_, _, width, height) = proposed;
    let aspect = f64::from(start.width.max(1)) / f64::from(start.height.max(1));
    let horizontal = edges.left || edges.right;
    let vertical = edges.top || edges.bottom;
    let width_leads = match (horizontal, vertical) {
        (true, true) => {
            let width_change =
                f64::from((width - start.width as i32).abs()) / f64::from(start.width.max(1));
            let height_change =
                f64::from((height - start.height as i32).abs()) / f64::from(start.height.max(1));
            width_change >= height_change
        }
        (true, false) => true,
        _ => false,
    };
    let (width, height) = if width_leads {
        (
            width.max(1),
            ((f64::from(width) / aspect).round() as i32).max(1),
        )
    } else {
        (
            ((f64::from(height) * aspect).round() as i32).max(1),
            height.max(1),
        )
    };
    // The edge opposite a moving one stays put.
    let x = if edges.left {
        current.x + current.width as i32 - width
    } else {
        current.x
    };
    let y = if edges.top {
        current.y + current.height as i32 - height
    } else {
        current.y
    };
    (x, y, width, height)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/dragging.rs"]
mod tests;
