//! The blocks on the Macros canvas (ADR-0014), with no
//! UI: stacks of blocks, "repeat" blocks holding stacks of their own, the
//! values typed into blocks, snapping, the selection, and copying.
//!
//! Positions are in canvas units (the grid's, before zooming). A stack is
//! a column of blocks: each block's top sits on the one above. A "repeat"
//! block is shaped like a C: its own stack (its body) sits inside the C,
//! `INDENT` in from its left edge, under its top bar. Dragging a block
//! takes it and every block under it in its stack, as in Scratch.

pub mod dragging;
pub mod embedding;
pub mod from_macro;
pub mod kinds;
pub mod lists;
pub mod palette;
pub mod places;
pub mod selection;
pub mod sizes;
pub mod to_macro;
pub mod values;
pub mod variables;

use crate::canvas::dragging::Snap;
use crate::canvas::lists::Stack;
use crate::canvas::values::Value;

/// The blocks on the canvas.
#[derive(Debug, Default)]
pub struct Canvas {
    /// Each block's kind, value and body (for "repeat"), by id. Ids are
    /// never reused: a deleted block keeps its place, so the window's rows
    /// stay put while dragging.
    kinds: Vec<i32>,
    values: Vec<[Value; 2]>,
    /// A macro variable dropped into a place (ADR-0014), by id and place:
    /// over the place's own value, which comes back when it is taken out.
    named: Vec<[Option<String>; 2]>,
    bodies: Vec<Vec<usize>>,
    /// An "if … else" block's second stack, by id.
    else_bodies: Vec<Vec<usize>>,
    deleted: Vec<bool>,
    /// Where a dragged variable or "is" block would go in (ADR-0014): a
    /// block and a place in it, as the window reports from the mouse.
    slot_target: Option<(usize, usize)>,
    pub(crate) stacks: Vec<Stack>,
    /// The stacks being dragged. The first is the one grabbed: it snaps;
    /// the others (the rest of the selection) keep their places beside it.
    pub dragging: Vec<Stack>,
    /// Where the grabbed block is in the grabbed stack.
    grab_offset: (f32, f32),
    snap: Option<Snap>,
    /// The selected blocks (ids).
    pub selected: Vec<usize>,
    /// Each kind's width, as the window draws it from the palette;
    /// `BLOCK_WIDTH` until the window says.
    pub widths: Vec<f32>,
}

#[cfg(test)]
#[path = "../../tests/unit/canvas/support.rs"]
mod test_support;
