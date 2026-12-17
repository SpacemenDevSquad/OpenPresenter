//! Selecting, copying and deleting blocks.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::REPEAT;
use crate::controller::macros::canvas::lists::{List, Stack};
use crate::controller::macros::canvas::sizes::BLOCK_HEIGHT;
use model::Block;

/// Copied blocks: columns of blocks, each at its top-left corner.
pub(crate) type CopiedBlocks = Vec<(f32, f32, Vec<Block>)>;

impl Canvas {
    /// Selects the blocks the box from (`x1`, `y1`) to (`x2`, `y2`)
    /// touches; with `add`, as well as the ones already selected.
    pub(crate) fn select_in(&mut self, (x1, y1): (f32, f32), (x2, y2): (f32, f32), add: bool) {
        let (left, right) = (x1.min(x2), x1.max(x2));
        let (top, bottom) = (y1.min(y2), y1.max(y2));
        if !add {
            self.selected.clear();
        }
        for (id, corner) in self.corners().into_iter().enumerate() {
            let Some((x, y, false)) = corner else {
                continue;
            };
            // A "repeat" block counts by its bars, not the body inside.
            let width = self.width(self.kinds[id]);
            let height = if self.kinds[id] == REPEAT {
                BLOCK_HEIGHT
            } else {
                self.height(id)
            };
            let touches = x <= right && x + width >= left && y <= bottom && y + height >= top;
            if touches && !self.deleted[id] && !self.selected.contains(&id) {
                self.selected.push(id);
            }
        }
    }

    /// Deletes the selected blocks (a "repeat" block with what is inside
    /// it): the blocks under one close the gap, as in Scratch. Returns
    /// whether any were.
    pub(crate) fn delete_selected(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        for id in std::mem::take(&mut self.selected) {
            if let Some((list, position)) = self.find(id) {
                self.list_mut(list).remove(position);
            }
            self.delete_tree(id);
        }
        self.stacks.retain(|stack| !stack.blocks.is_empty());
        true
    }

    /// The selected blocks, to paste later: in each list, its selected
    /// blocks (with what is inside them), in order, as a column where the
    /// first of them is. Blocks inside a selected "repeat" block come with
    /// it.
    pub(crate) fn copy_selected(&self) -> CopiedBlocks {
        let corners = self.corners();
        let mut copied = Vec::new();
        for (list, _, _) in self.lists() {
            if let List::Body(owner) | List::Else(owner) = list
                && self.inside_selected(owner)
            {
                continue;
            }
            let chosen: Vec<usize> = self
                .list(list)
                .iter()
                .copied()
                .filter(|id| self.selected.contains(id))
                .collect();
            if let Some(&first) = chosen.first() {
                let (x, y, _) = corners[first].unwrap_or_default();
                copied.push((x, y, chosen.iter().map(|id| self.to_block(*id)).collect()));
            }
        }
        copied
    }

    /// Whether block `id` is selected or inside a selected "repeat" block.
    fn inside_selected(&self, id: usize) -> bool {
        self.selected.contains(&id)
            || matches!(
                self.find(id),
                Some((List::Body(owner) | List::Else(owner), _)) if self.inside_selected(owner)
            )
    }

    /// Puts copies of `copied` on the canvas, `offset` canvas units right
    /// of and below where they were, and selects them.
    pub(crate) fn paste(&mut self, copied: &CopiedBlocks, offset: f32) {
        self.selected.clear();
        for (x, y, blocks) in copied {
            let ids: Vec<usize> = blocks.iter().map(|block| self.add_block(block)).collect();
            self.selected.extend(&ids);
            self.stacks.push(Stack {
                x: x + offset,
                y: y + offset,
                blocks: ids,
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/selection.rs"]
mod tests;
