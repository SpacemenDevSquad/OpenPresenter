//! Dragging blocks, and snapping them together.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{is_hat, stands_alone};
use crate::controller::macros::canvas::lists::{List, Stack};
use crate::controller::macros::canvas::sizes::SNAP_DISTANCE;

/// Where a dragged stack would snap on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Snap {
    /// Into `list` at position `at` (the blocks from there on move down
    /// below the dropped ones): under a block, or at the top of a "repeat"
    /// block's body.
    Insert { list: List, at: usize },
    /// On top of stack `stack`.
    Before { stack: usize },
}

impl Canvas {
    /// A new block of `kind` from the palette, dragged with its top-left
    /// corner at (`x`, `y`), and selected. Returns its id.
    pub(crate) fn start_new(&mut self, kind: i32, x: f32, y: f32) -> usize {
        let id = self.add(kind);
        self.dragging = vec![Stack {
            x,
            y,
            blocks: vec![id],
        }];
        self.grab_offset = (0.0, 0.0);
        self.selected = vec![id];
        self.snap = self.find_snap();
        id
    }

    /// Block `id` was pressed: with `add` (⌘ or Shift) it joins the
    /// selection or leaves it; otherwise it is selected, unless it already
    /// is (so a selection can be dragged by any of its blocks).
    pub(crate) fn press(&mut self, id: usize, add: bool) {
        if add {
            match self.selected.iter().position(|selected| *selected == id) {
                Some(position) => {
                    self.selected.remove(position);
                }
                None => self.selected.push(id),
            }
        } else if !self.selected.contains(&id) {
            self.selected = vec![id];
        }
    }

    /// Whether block `id` moves with a cut in `cuts` (list, position): it
    /// is in one, or inside a "repeat" block that is.
    fn covered(&self, id: usize, cuts: &[(List, usize)], skip: Option<usize>) -> bool {
        let Some((list, position)) = self.find(id) else {
            return false;
        };
        let cut_here = cuts
            .iter()
            .enumerate()
            .any(|(index, (cut, from))| Some(index) != skip && *cut == list && position >= *from);
        cut_here
            || match list {
                List::Body(owner) | List::Else(owner) => self.covered(owner, cuts, None),
                List::Stack(_) => false,
            }
    }

    /// Starts dragging block `id`, with every block under it; if it is
    /// selected, every selected block (and those under them) comes along.
    pub(crate) fn start_drag(&mut self, id: usize) -> bool {
        let Some((home, position)) = self.find(id) else {
            return false;
        };
        if !self.selected.contains(&id) {
            self.selected = vec![id];
        }
        // In each list, its selected blocks from the highest one down (in
        // the grabbed block's list, from it at the latest).
        let mut cuts: Vec<(List, usize)> = Vec::new();
        for (list, _, _) in self.lists() {
            let blocks = self.list(list);
            let first = blocks
                .iter()
                .position(|block| self.selected.contains(block));
            let first = match (first, list == home) {
                (Some(first), true) => Some(first.min(position)),
                (None, true) => Some(position),
                (first, false) => first,
            };
            if let Some(first) = first {
                cuts.push((list, first));
            }
        }
        // A cut inside a "repeat" block that moves anyway goes with it.
        let kept: Vec<(List, usize)> = cuts
            .iter()
            .enumerate()
            .filter(|(index, (list, from))| {
                !self.covered(self.list(*list)[*from], &cuts, Some(*index))
            })
            .map(|(_, cut)| *cut)
            .collect();
        let corners = self.corners();
        // The grabbed block moves with the cut that holds it (or holds the
        // "repeat" block it is in): that cut goes first.
        let grabbed_cut = kept
            .iter()
            .position(|cut| self.covered(id, std::slice::from_ref(cut), None))
            .unwrap_or(0);
        let mut chunks = Vec::new();
        let mut ordered = kept.clone();
        ordered.swap(0, grabbed_cut.min(kept.len().saturating_sub(1)));
        for (list, from) in ordered {
            let head = self.list(list)[from];
            let (x, y, _) = corners[head].unwrap_or_default();
            let blocks = self.list_mut(list).split_off(from);
            chunks.push(Stack { x, y, blocks });
        }
        let Some(first) = chunks.first() else {
            return false;
        };
        let (grab_x, grab_y, _) = corners[id].unwrap_or_default();
        self.grab_offset = (grab_x - first.x, grab_y - first.y);
        self.stacks.retain(|stack| !stack.blocks.is_empty());
        self.dragging = chunks;
        self.snap = self.find_snap();
        true
    }

    /// The grabbed block's top-left corner moved to (`x`, `y`); the other
    /// dragged blocks move with it.
    pub(crate) fn drag_to(&mut self, x: f32, y: f32) {
        let Some(first) = self.dragging.first() else {
            return;
        };
        let (dx, dy) = (
            x - self.grab_offset.0 - first.x,
            y - self.grab_offset.1 - first.y,
        );
        for stack in &mut self.dragging {
            stack.x += dx;
            stack.y += dy;
        }
        self.snap = self.find_snap();
    }

    /// The drag ended: the grabbed blocks snap on where shown (or stay
    /// where they are), and so do the others; or all are deleted (dropped
    /// on the palette, `delete`).
    pub(crate) fn drop(&mut self, delete: bool) {
        // A variable or "is" block let go over a place it fits goes in.
        let target = self.slot_target.take();
        if !delete
            && let [Stack { blocks, .. }] = self.dragging.as_slice()
            && let [id] = blocks.as_slice()
            && let Some((into, place)) = target
        {
            let id = *id;
            if self.embed(id, into, place) {
                self.dragging.clear();
                self.snap = None;
                self.deleted[id] = true;
                self.selected = vec![into];
                return;
            }
        }
        let dragged = std::mem::take(&mut self.dragging);
        let snap = self.snap.take();
        if delete {
            for stack in &dragged {
                for &id in &stack.blocks {
                    self.delete_tree(id);
                }
            }
            self.selected.retain(|id| !self.deleted[*id]);
            return;
        }
        let mut dragged = dragged.into_iter();
        let Some(grabbed) = dragged.next() else {
            return;
        };
        match snap {
            None => self.stacks.push(grabbed),
            Some(Snap::Insert { list, at }) => {
                let target = self.list_mut(list);
                let at = at.min(target.len());
                target.splice(at..at, grabbed.blocks);
            }
            Some(Snap::Before { stack }) => {
                let chunk_height = self.stack_height(&grabbed.blocks);
                let target = &mut self.stacks[stack];
                target.y -= chunk_height;
                let below = std::mem::take(&mut target.blocks);
                target.blocks = grabbed.blocks;
                target.blocks.extend(below);
            }
        }
        self.stacks.extend(dragged);
    }

    /// The window reports that the dragged block is over place `place` of
    /// block `into` (`over`), or no longer is.
    pub(crate) fn hover(&mut self, into: usize, place: usize, over: bool) {
        if over {
            self.slot_target = Some((into, place));
        } else if self.slot_target == Some((into, place)) {
            self.slot_target = None;
        }
    }

    /// Where the grabbed blocks would snap on, as their first block drawn
    /// there: its kind and top-left corner.
    pub(crate) fn ghost(&self) -> Option<(i32, f32, f32)> {
        let grabbed = self.dragging.first()?;
        let first = self.kinds[*grabbed.blocks.first()?];
        let (x, y) = match self.snap? {
            Snap::Insert { list, at } => {
                let (_, x, y) = self
                    .lists()
                    .into_iter()
                    .find(|(known, _, _)| *known == list)?;
                (x, y + self.stack_height(&self.list(list)[..at]))
            }
            Snap::Before { stack } => {
                let target = &self.stacks[stack];
                (target.x, target.y - self.stack_height(&grabbed.blocks))
            }
        };
        Some((first, x, y))
    }

    /// The nearest place the grabbed blocks can snap on: under any block,
    /// or at the top of a "repeat" block's body (unless they start with a
    /// hat block); or on top of a stack (unless it starts with one).
    fn find_snap(&self) -> Option<Snap> {
        let grabbed = self.dragging.first()?;
        let first = self.kinds[*grabbed.blocks.first()?];
        // What goes into places (variables, timers, "join", checks) stands alone.
        if stands_alone(first) {
            return None;
        }
        let dragged_height = self.stack_height(&grabbed.blocks);
        let distance = |x: f32, y: f32| ((grabbed.x - x).powi(2) + (grabbed.y - y).powi(2)).sqrt();
        let mut best: Option<(f32, Snap)> = None;
        let mut consider = |gap: f32, snap: Snap| {
            if gap <= SNAP_DISTANCE && best.is_none_or(|(nearest, _)| gap < nearest) {
                best = Some((gap, snap));
            }
        };
        for (list, x, y) in self.lists() {
            let blocks = self.list(list);
            // Nothing stacks on a block that stands alone.
            if blocks
                .first()
                .is_some_and(|top| stands_alone(self.kinds[*top]))
            {
                continue;
            }
            if !is_hat(first) {
                if matches!(list, List::Body(_) | List::Else(_)) {
                    consider(distance(x, y), Snap::Insert { list, at: 0 });
                }
                let mut bottom = y;
                for (position, &block) in blocks.iter().enumerate() {
                    bottom += self.height(block);
                    consider(
                        distance(x, bottom),
                        Snap::Insert {
                            list,
                            at: position + 1,
                        },
                    );
                }
            }
            if let List::Stack(stack) = list
                && blocks.first().is_some_and(|top| !is_hat(self.kinds[*top]))
            {
                consider(distance(x, y - dragged_height), Snap::Before { stack });
            }
        }
        best.map(|(_, snap)| snap)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/dragging.rs"]
mod tests;
