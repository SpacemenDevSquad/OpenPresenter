//! The stacks of blocks, and the ones inside others.

use crate::canvas::Canvas;
use crate::canvas::kinds::{IF_ELSE, holds_blocks};
use crate::canvas::sizes::{BLOCK_HEIGHT, ELSE_BAR, INDENT};

/// A column of blocks (block ids), its top-left corner at `x`, `y`.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its blocks, top first.
    pub blocks: Vec<usize>,
}

/// A list of blocks: a stack on the canvas, or the stack inside a block
/// shaped like a C (an "if … else" block has two).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    /// Stack number `n` on the canvas.
    Stack(usize),
    /// The stack inside block `id`.
    Body(usize),
    /// The second stack inside "if … else" block `id`.
    Else(usize),
}

impl Canvas {
    pub(crate) fn list(&self, list: List) -> &Vec<usize> {
        match list {
            List::Stack(index) => &self.stacks[index].blocks,
            List::Body(id) => &self.bodies[id],
            List::Else(id) => &self.else_bodies[id],
        }
    }

    pub(crate) fn list_mut(&mut self, list: List) -> &mut Vec<usize> {
        match list {
            List::Stack(index) => &mut self.stacks[index].blocks,
            List::Body(id) => &mut self.bodies[id],
            List::Else(id) => &mut self.else_bodies[id],
        }
    }

    /// Every list on the canvas (not being dragged): the stacks, then the
    /// bodies of the "repeat" blocks in them, with where each starts.
    pub(crate) fn lists(&self) -> Vec<(List, f32, f32)> {
        let mut lists = Vec::new();
        for (index, stack) in self.stacks.iter().enumerate() {
            lists.push((List::Stack(index), stack.x, stack.y));
            self.body_lists(&stack.blocks, stack.x, stack.y, &mut lists);
        }
        lists
    }

    fn body_lists(&self, blocks: &[usize], x: f32, mut y: f32, lists: &mut Vec<(List, f32, f32)>) {
        for &id in blocks {
            if holds_blocks(self.kinds[id]) {
                let (body_x, body_y) = (x + INDENT, y + BLOCK_HEIGHT);
                lists.push((List::Body(id), body_x, body_y));
                self.body_lists(&self.bodies[id], body_x, body_y, lists);
            }
            if self.kinds[id] == IF_ELSE {
                let else_y = y + BLOCK_HEIGHT + self.body_height(id) + ELSE_BAR;
                lists.push((List::Else(id), x + INDENT, else_y));
                self.body_lists(&self.else_bodies[id], x + INDENT, else_y, lists);
            }
            y += self.height(id);
        }
    }

    /// Where block `id` is: its list and position (not the dragged ones).
    pub(crate) fn find(&self, id: usize) -> Option<(List, usize)> {
        self.lists().into_iter().find_map(|(list, _, _)| {
            self.list(list)
                .iter()
                .position(|block| *block == id)
                .map(|position| (list, position))
        })
    }

    /// Marks block `id` and everything inside it deleted.
    pub(crate) fn delete_tree(&mut self, id: usize) {
        self.deleted[id] = true;
        let inside: Vec<usize> = self.bodies[id]
            .iter()
            .chain(&self.else_bodies[id])
            .copied()
            .collect();
        for inner in inside {
            self.delete_tree(inner);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/canvas/lists.rs"]
mod tests;
