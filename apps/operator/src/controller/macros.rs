//! The Macros tab's block canvas (Phase 11, ADR-0064).
//!
//! Macros will be made of blocks snapped together, as in Scratch. This
//! first step is the place to build them: blocks are dragged from the
//! palette onto a grid, moved, snapped into stacks and pulled apart, and
//! dropped back on the palette to delete them. The blocks are samples that
//! only look like what they will do: nothing runs and nothing is saved.
//!
//! Positions are in canvas units (the grid's, before zooming). A stack is
//! a column of blocks: each block's top sits on the one above. Dragging a
//! block takes it and every block under it, as in Scratch.

use super::Controller;
use crate::ui::{MacroBlock, Macros};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The sample blocks (the window names and colors them the same way).
/// "When this macro runs" starts a macro: a hat block, always on top.
pub(super) const WHEN_MACRO_RUNS: i32 = 0;

/// A block's height, without the tab under it.
const BLOCK_HEIGHT: f32 = 48.0;
/// A hat block's height, its dome included.
const HAT_HEIGHT: f32 = 64.0;
/// How close (in canvas units) a dragged stack has to come to snap on.
const SNAP_DISTANCE: f32 = 32.0;

fn is_hat(kind: i32) -> bool {
    kind == WHEN_MACRO_RUNS
}

fn height(kind: i32) -> f32 {
    if is_hat(kind) {
        HAT_HEIGHT
    } else {
        BLOCK_HEIGHT
    }
}

/// A column of blocks (block ids), its top-left corner at `x`, `y`.
#[derive(Debug, Clone, PartialEq)]
struct Stack {
    x: f32,
    y: f32,
    blocks: Vec<usize>,
}

/// Where a dragged stack would snap on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Snap {
    /// Under block `position` of stack `stack` (the blocks under it move
    /// down below the dropped ones).
    After { stack: usize, position: usize },
    /// On top of stack `stack`.
    Before { stack: usize },
}

/// The blocks on the canvas.
#[derive(Debug, Default)]
pub(super) struct Canvas {
    /// Each block's kind, by id. Ids are never reused: a deleted block
    /// keeps its place, so the window's rows stay put while dragging.
    kinds: Vec<i32>,
    deleted: Vec<bool>,
    stacks: Vec<Stack>,
    /// The stack being dragged, if any.
    dragging: Option<Stack>,
    snap: Option<Snap>,
}

/// Where a block is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub kind: i32,
    pub x: f32,
    pub y: f32,
    pub shown: bool,
    pub dragged: bool,
}

impl Canvas {
    /// A new block of `kind` from the palette, dragged with its top-left
    /// corner at (`x`, `y`). Returns its id.
    fn start_new(&mut self, kind: i32, x: f32, y: f32) -> usize {
        let id = self.kinds.len();
        self.kinds.push(kind);
        self.deleted.push(false);
        self.dragging = Some(Stack {
            x,
            y,
            blocks: vec![id],
        });
        self.snap = self.find_snap();
        id
    }

    /// Starts dragging block `id`, with every block under it.
    fn start_drag(&mut self, id: usize) -> bool {
        let Some((stack, position)) = self.find(id) else {
            return false;
        };
        let source = &mut self.stacks[stack];
        let above: f32 = source.blocks[..position]
            .iter()
            .map(|block| height(self.kinds[*block]))
            .sum();
        let chunk = Stack {
            x: source.x,
            y: source.y + above,
            blocks: source.blocks.split_off(position),
        };
        if source.blocks.is_empty() {
            self.stacks.remove(stack);
        }
        self.dragging = Some(chunk);
        self.snap = self.find_snap();
        true
    }

    /// The dragged blocks' top-left corner moved to (`x`, `y`).
    fn drag_to(&mut self, x: f32, y: f32) {
        if let Some(dragging) = &mut self.dragging {
            dragging.x = x;
            dragging.y = y;
        }
        self.snap = self.find_snap();
    }

    /// The drag ended: the blocks snap on where shown, or stay where they
    /// are, or are deleted (dropped on the palette, `delete`).
    fn drop(&mut self, delete: bool) {
        let (Some(dragged), snap) = (self.dragging.take(), self.snap.take()) else {
            return;
        };
        if delete {
            for id in dragged.blocks {
                self.deleted[id] = true;
            }
            return;
        }
        match snap {
            None => self.stacks.push(dragged),
            Some(Snap::After { stack, position }) => {
                let target = &mut self.stacks[stack].blocks;
                let rest = target.split_off(position + 1);
                target.extend(dragged.blocks);
                target.extend(rest);
            }
            Some(Snap::Before { stack }) => {
                let chunk_height = self.stack_height(&dragged.blocks);
                let target = &mut self.stacks[stack];
                target.y -= chunk_height;
                let below = std::mem::take(&mut target.blocks);
                target.blocks = dragged.blocks;
                target.blocks.extend(below);
            }
        }
    }

    /// Where the dragged blocks would snap on, as the first dragged block
    /// drawn there: its kind and top-left corner.
    fn ghost(&self) -> Option<(i32, f32, f32)> {
        let dragging = self.dragging.as_ref()?;
        let first = self.kinds[*dragging.blocks.first()?];
        let (x, y) = match self.snap? {
            Snap::After { stack, position } => {
                let target = &self.stacks[stack];
                (
                    target.x,
                    target.y + self.stack_height(&target.blocks[..=position]),
                )
            }
            Snap::Before { stack } => {
                let target = &self.stacks[stack];
                (target.x, target.y - self.stack_height(&dragging.blocks))
            }
        };
        Some((first, x, y))
    }

    /// Where every block is drawn, by id.
    fn places(&self) -> Vec<Place> {
        let mut places: Vec<Place> = self
            .kinds
            .iter()
            .map(|&kind| Place {
                kind,
                x: 0.0,
                y: 0.0,
                shown: false,
                dragged: false,
            })
            .collect();
        let stacks = self
            .stacks
            .iter()
            .map(|stack| (stack, false))
            .chain(self.dragging.iter().map(|stack| (stack, true)));
        for (stack, dragged) in stacks {
            let mut y = stack.y;
            for &id in &stack.blocks {
                places[id] = Place {
                    kind: self.kinds[id],
                    x: stack.x,
                    y,
                    shown: !self.deleted[id],
                    dragged,
                };
                y += height(self.kinds[id]);
            }
        }
        places
    }

    fn find(&self, id: usize) -> Option<(usize, usize)> {
        self.stacks.iter().enumerate().find_map(|(stack, found)| {
            found
                .blocks
                .iter()
                .position(|block| *block == id)
                .map(|position| (stack, position))
        })
    }

    fn stack_height(&self, blocks: &[usize]) -> f32 {
        blocks.iter().map(|block| height(self.kinds[*block])).sum()
    }

    /// The nearest place the dragged blocks can snap on: under any block
    /// (unless they start with a hat block), or on top of a stack (unless
    /// it starts with one).
    fn find_snap(&self) -> Option<Snap> {
        let dragging = self.dragging.as_ref()?;
        let first = self.kinds[*dragging.blocks.first()?];
        let dragged_height = self.stack_height(&dragging.blocks);
        let distance =
            |x: f32, y: f32| ((dragging.x - x).powi(2) + (dragging.y - y).powi(2)).sqrt();
        let mut best: Option<(f32, Snap)> = None;
        let mut consider = |gap: f32, snap: Snap| {
            if gap <= SNAP_DISTANCE && best.is_none_or(|(nearest, _)| gap < nearest) {
                best = Some((gap, snap));
            }
        };
        for (index, stack) in self.stacks.iter().enumerate() {
            if !is_hat(first) {
                let mut bottom = stack.y;
                for (position, &block) in stack.blocks.iter().enumerate() {
                    bottom += height(self.kinds[block]);
                    consider(
                        distance(stack.x, bottom),
                        Snap::After {
                            stack: index,
                            position,
                        },
                    );
                }
            }
            if stack
                .blocks
                .first()
                .is_some_and(|top| !is_hat(self.kinds[*top]))
            {
                consider(
                    distance(stack.x, stack.y - dragged_height),
                    Snap::Before { stack: index },
                );
            }
        }
        best.map(|(_, snap)| snap)
    }
}

/// The Macros tab's state.
#[derive(Default)]
pub(super) struct MacrosState {
    canvas: Canvas,
    /// The window's rows, one per block id, changed in place so the block
    /// being dragged keeps the mouse.
    rows: Rc<VecModel<MacroBlock>>,
    /// The window shows `rows` (given to it once).
    attached: bool,
}

impl Controller {
    /// A block was dragged out of the palette: a new one, dragged with its
    /// top-left corner at (`x`, `y`) on the canvas.
    pub fn macros_start_new(&mut self, kind: i32, x: f32, y: f32) {
        self.macros.canvas.start_new(kind, x, y);
        self.show_macro_canvas();
    }

    /// Block `id` started being dragged (with the blocks under it).
    pub fn macros_drag_start(&mut self, id: usize) {
        if self.macros.canvas.start_drag(id) {
            self.show_macro_canvas();
        }
    }

    /// The dragged blocks moved to (`x`, `y`) on the canvas.
    pub fn macros_drag_to(&mut self, x: f32, y: f32) {
        self.macros.canvas.drag_to(x, y);
        self.show_macro_canvas();
    }

    /// The drag ended; `delete` if it ended on the palette.
    pub fn macros_drop(&mut self, delete: bool) {
        self.macros.canvas.drop(delete);
        self.show_macro_canvas();
    }

    /// Shows the canvas's blocks, and where dragged ones would snap on.
    fn show_macro_canvas(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows = &self.macros.rows;
        for (id, place) in self.macros.canvas.places().into_iter().enumerate() {
            let row = MacroBlock {
                kind: place.kind,
                x: place.x,
                y: place.y,
                shown: place.shown,
                dragged: place.dragged,
            };
            if id >= rows.row_count() {
                rows.push(row);
            } else if rows.row_data(id).as_ref() != Some(&row) {
                rows.set_row_data(id, row);
            }
        }
        let macros = ui.global::<Macros>();
        if !self.macros.attached {
            self.macros.attached = true;
            macros.set_blocks(ModelRc::from(self.macros.rows.clone()));
        }
        match self.macros.canvas.ghost() {
            Some((kind, x, y)) => {
                macros.set_ghost_kind(kind);
                macros.set_ghost_x(x);
                macros.set_ghost_y(y);
                macros.set_ghost_shown(true);
            }
            None => macros.set_ghost_shown(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEXT_SLIDE: i32 = 1;
    const CLEAR: i32 = 3;

    /// A canvas with one stack: "when this macro runs", then "next slide",
    /// at (100, 100).
    fn canvas() -> Canvas {
        let mut canvas = Canvas::default();
        canvas.start_new(WHEN_MACRO_RUNS, 100.0, 100.0);
        canvas.drop(false);
        canvas.start_new(NEXT_SLIDE, 103.0, 166.0);
        canvas.drop(false);
        canvas
    }

    #[test]
    fn a_block_dropped_under_another_snaps_on() {
        let canvas = canvas();
        assert_eq!(canvas.stacks.len(), 1, "snapped into one stack");
        assert_eq!(canvas.stacks[0].blocks, vec![0, 1]);
        let places = canvas.places();
        assert_eq!((places[1].x, places[1].y), (100.0, 164.0), "under the hat");
    }

    #[test]
    fn far_away_a_block_starts_its_own_stack() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 500.0, 500.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
    }

    #[test]
    fn dragging_a_block_takes_the_ones_under_it() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 100.0, 212.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0, 1, 2]);
        // Pull "next slide" (and "clear" under it) away.
        assert!(canvas.start_drag(1));
        canvas.drag_to(600.0, 600.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0]);
        assert_eq!(canvas.stacks[1].blocks, vec![1, 2]);
        assert_eq!((canvas.stacks[1].x, canvas.stacks[1].y), (600.0, 600.0));
    }

    #[test]
    fn a_block_dropped_into_a_stack_goes_in_between() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 100.0, 212.0);
        canvas.drop(false);
        // A new block under the hat: "next slide" and "clear" move down.
        canvas.start_new(NEXT_SLIDE, 98.0, 166.0);
        assert!(canvas.ghost().is_some(), "where it would go shows");
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0, 3, 1, 2]);
    }

    #[test]
    fn hat_blocks_stay_on_top() {
        let mut canvas = canvas();
        // A hat can't go under a block...
        canvas.start_new(WHEN_MACRO_RUNS, 100.0, 212.0);
        assert!(canvas.ghost().is_none());
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
        // ...nor can anything go on top of one.
        canvas.start_new(CLEAR, 100.0, 52.0);
        assert!(canvas.ghost().is_none());
    }

    #[test]
    fn a_block_snaps_on_top_of_a_stack() {
        let mut canvas = Canvas::default();
        canvas.start_new(CLEAR, 300.0, 300.0);
        canvas.drop(false);
        canvas.start_new(NEXT_SLIDE, 302.0, 250.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 1);
        assert_eq!(canvas.stacks[0].blocks, vec![1, 0]);
        assert_eq!(canvas.stacks[0].y, 252.0, "the stack grows upward");
    }

    #[test]
    fn dropped_on_the_palette_blocks_are_deleted() {
        let mut canvas = canvas();
        assert!(canvas.start_drag(0));
        canvas.drop(true);
        assert!(canvas.stacks.is_empty());
        assert!(canvas.places().iter().all(|place| !place.shown));
    }
}
