//! Moving and resizing elements smoothly.
//!
//! Redrawing the whole slide on every mouse move lagged behind the mouse
//! (the owner saw pictures jitter after their frame). Instead, when a drag
//! starts, each dragged element is drawn once on its own (a "sprite") and
//! the slide once without them; the window then moves the sprites with the
//! mouse at no cost. When the drag ends, the slide is drawn whole again
//! and the sprites go once that drawing arrives.

use super::super::Controller;
use super::super::to_slint_image;
use crate::previews::{self, Purpose};
use model::{Element, Frame, Rectangle};
use slide_render::RenderedSlide;

/// A drag in progress.
#[derive(Debug, Clone)]
pub(in crate::controller) struct Drag {
    /// Which drag this is (sprites of older drags are ignored).
    id: u64,
    /// The dragged elements and their frames when the drag started.
    start: Vec<(usize, Frame)>,
}

impl Controller {
    /// A move or resize step on `indices`: starts a drag the first time.
    pub(super) fn drag_step(&mut self, indices: &[usize]) {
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
        for (index, frame) in &start {
            self.previews.request(previews::Job {
                purpose: Purpose::Sprite {
                    drag: id,
                    index: *index,
                },
                slide: slide.clone(),
                slide_size,
                caret_box: None,
                width: ((frame.width as f32 * scale).ceil() as u32).max(1),
                height: ((frame.height as f32 * scale).ceil() as u32).max(1),
            });
        }
        // The slide without them (it doesn't change while they move).
        self.request_editor_image();
    }

    /// The drag ended: draws the slide whole again.
    pub(super) fn drag_end(&mut self) {
        self.editor.drag = None;
    }

    /// The frame a dragged element had when the drag started.
    pub(super) fn drag_start_frame(&self, index: usize) -> Option<Frame> {
        let drag = self.editor.drag.as_ref()?;
        drag.start
            .iter()
            .find(|(dragged, _)| *dragged == index)
            .map(|(_, frame)| *frame)
    }

    /// The slide to draw for the editor: while dragging, without the
    /// dragged elements (their sprites show them). Each is swapped for an
    /// invisible rectangle, so every other element keeps its number.
    pub(super) fn slide_to_draw(&self, slide: &model::Slide) -> model::Slide {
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
    pub(in crate::controller) fn sprite_drawn(
        &mut self,
        drag: u64,
        index: usize,
        image: &RenderedSlide,
    ) {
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
    pub(super) fn drop_sprites_after_drag(&mut self) {
        if self.editor.drag.is_none() && !self.editor.sprites.is_empty() {
            self.editor.sprites.clear();
            self.show_editor_elements();
        }
    }
}

/// Which edges a resize handle moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Edges {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

impl Edges {
    /// From the window's numbers: 1 left, 2 right, 4 top, 8 bottom.
    pub(super) fn from_bits(bits: i32) -> Self {
        Self {
            left: bits & 1 != 0,
            right: bits & 2 != 0,
            top: bits & 4 != 0,
            bottom: bits & 8 != 0,
        }
    }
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
pub(super) fn keep_aspect(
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
mod tests {
    use super::*;

    const START: Frame = Frame {
        x: 100,
        y: 100,
        width: 400,
        height: 200,
    };

    fn edges(bits: i32) -> Edges {
        Edges::from_bits(bits)
    }

    #[test]
    fn corner_handles_keep_the_shape() {
        // Bottom-right, dragged mostly right: the height follows.
        assert_eq!(
            keep_aspect(START, START, (100, 100, 500, 210), edges(2 | 8)),
            (100, 100, 500, 250)
        );
        // Top-left, dragged mostly up: the width follows, and the bottom
        // right corner stays.
        assert_eq!(
            keep_aspect(START, START, (90, 50, 410, 250), edges(1 | 4)),
            (0, 50, 500, 250)
        );
    }

    #[test]
    fn a_steady_mouse_gives_a_steady_size() {
        // The flicker the owner saw: after one step the frame is taller
        // than the mouse asked for, so the handle's next report has a
        // height that doesn't match the mouse. The size must not change.
        let first = keep_aspect(START, START, (100, 100, 600, 220), edges(2 | 8));
        assert_eq!(first, (100, 100, 600, 300));
        let current = Frame {
            x: first.0,
            y: first.1,
            width: first.2 as u32,
            height: first.3 as u32,
        };
        // Same mouse position: the right edge still at 700 (width 600); the
        // bottom handle now 80 px below the mouse.
        let again = keep_aspect(START, current, (100, 100, 600, 220), edges(2 | 8));
        assert_eq!(again, first);
    }

    #[test]
    fn side_handles_keep_the_shape() {
        // The right edge: taller with the width.
        assert_eq!(
            keep_aspect(START, START, (100, 100, 600, 200), edges(2)),
            (100, 100, 600, 300)
        );
        // The top edge: the bottom stays.
        assert_eq!(
            keep_aspect(START, START, (100, 0, 400, 300), edges(4)),
            (100, 0, 600, 300)
        );
    }
}
