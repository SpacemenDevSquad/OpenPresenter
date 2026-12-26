//! Where every block is.

use crate::canvas::Canvas;
use crate::canvas::kinds::{IF_ELSE, JOIN, TIMER, holds_blocks, variable_kind};
use crate::canvas::sizes::{BLOCK_HEIGHT, ELSE_BAR, INDENT};
use crate::canvas::values::{Choice, Value, side_text};
use model::Input;

/// Where a block is drawn, and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Which block it is (see `kinds`).
    pub kind: i32,
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// On the canvas (not in a block dropped somewhere else).
    pub shown: bool,
    /// Being dragged.
    pub dragged: bool,
    /// Selected.
    pub selected: bool,
    /// Its first value as the block shows it ("" for none, or nothing
    /// chosen yet).
    pub value: String,
    /// Its second value, the same way.
    pub value2: String,
    /// A block shaped like a C: the height of the stack inside it (0 for
    /// others).
    pub body_height: f32,
    /// An "if … else" block's second stack's height.
    pub else_height: f32,
    /// What kind of variable fills the first place (a variable block's
    /// kind; -1 for none): a side of "is", or a variable dropped in.
    pub value_kind: i32,
    /// The same for the second place.
    pub value2_kind: i32,
    /// An "if"'s condition: whether one is dropped in, its sides (shown,
    /// and their kinds), and whether it is "is not".
    pub condition: Option<ShownCondition>,
    /// How many blocks it is inside: drawn over them, so its outline
    /// shows when selected.
    pub depth: i32,
}

/// An "if"'s condition as it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownCondition {
    /// Its left side as it shows.
    pub left: String,
    /// The kind of variable on the left (-1 for typed text).
    pub left_kind: i32,
    /// Its right side as it shows.
    pub right: String,
    /// The kind of variable on the right (-1 for typed text).
    pub right_kind: i32,
    /// "is not" rather than "is".
    pub negated: bool,
    /// A timer check (ADR-0014): -1 none, 0 "is done", 1 "is running";
    /// its timer shows as the left side.
    pub timer_check: i32,
}

impl Canvas {
    /// Where every block (on the canvas and being dragged) is drawn: its
    /// top-left corner, by id.
    pub(crate) fn corners(&self) -> Vec<Option<(f32, f32, bool)>> {
        let mut corners = vec![None; self.kinds.len()];
        let stacks = self
            .stacks
            .iter()
            .map(|stack| (stack, false))
            .chain(self.dragging.iter().map(|stack| (stack, true)));
        for (stack, dragged) in stacks {
            self.place_column(&stack.blocks, stack.x, stack.y, dragged, &mut corners);
        }
        corners
    }

    fn place_column(
        &self,
        blocks: &[usize],
        x: f32,
        mut y: f32,
        dragged: bool,
        corners: &mut Vec<Option<(f32, f32, bool)>>,
    ) {
        for &id in blocks {
            corners[id] = Some((x, y, dragged));
            if holds_blocks(self.kinds[id]) {
                self.place_column(
                    &self.bodies[id],
                    x + INDENT,
                    y + BLOCK_HEIGHT,
                    dragged,
                    corners,
                );
            }
            if self.kinds[id] == IF_ELSE {
                self.place_column(
                    &self.else_bodies[id],
                    x + INDENT,
                    y + BLOCK_HEIGHT + self.body_height(id) + ELSE_BAR,
                    dragged,
                    corners,
                );
            }
            y += self.height(id);
        }
    }

    /// Where every block is drawn, by id.
    #[cfg(test)]
    pub(crate) fn places(&self) -> Vec<Place> {
        self.places_named(&|_, id| id.to_string(), &str::to_string)
    }

    /// Where every block is drawn, by id, with chosen macros and props
    /// shown by name (`name_of`).
    pub fn places_named(
        &self,
        name_of: &dyn Fn(Choice, i64) -> String,
        display_name: &dyn Fn(&str) -> String,
    ) -> Vec<Place> {
        let depths = self.depths();
        self.corners()
            .into_iter()
            .enumerate()
            .map(|(id, corner)| {
                let (x, y, dragged) = corner.unwrap_or_default();
                Place {
                    kind: self.kinds[id],
                    x,
                    y,
                    shown: corner.is_some() && !self.deleted[id],
                    dragged,
                    selected: self.selected.contains(&id),
                    value: self.value_text(id, 0, name_of, display_name),
                    value2: self.value_text(id, 1, name_of, display_name),
                    body_height: if holds_blocks(self.kinds[id]) {
                        self.body_height(id)
                    } else {
                        0.0
                    },
                    else_height: if self.kinds[id] == IF_ELSE {
                        self.else_height(id)
                    } else {
                        0.0
                    },
                    value_kind: self.side_kind(id, 0),
                    value2_kind: self.side_kind(id, 1),
                    condition: self.shown_condition(id, name_of, display_name),
                    depth: depths[id],
                }
            })
            .collect()
    }

    /// How many blocks each block is inside (by id).
    fn depths(&self) -> Vec<i32> {
        fn mark(canvas: &Canvas, blocks: &[usize], depth: i32, depths: &mut [i32]) {
            for &id in blocks {
                depths[id] = depth;
                mark(canvas, &canvas.bodies[id], depth + 1, depths);
                mark(canvas, &canvas.else_bodies[id], depth + 1, depths);
            }
        }
        let mut depths = vec![0; self.kinds.len()];
        for stack in self.stacks.iter().chain(&self.dragging) {
            mark(self, &stack.blocks, 0, &mut depths);
        }
        depths
    }

    /// An "if"'s condition as block `id` shows it.
    fn shown_condition(
        &self,
        id: usize,
        name_of: &dyn Fn(Choice, i64) -> String,
        display_name: &dyn Fn(&str) -> String,
    ) -> Option<ShownCondition> {
        let Value::Condition(Some(condition)) = &self.values[id][0] else {
            return None;
        };
        let side = |side: &Option<model::Side>| {
            side.as_ref().map_or((String::new(), -1), |side| {
                (
                    side_text(side, name_of, display_name),
                    self.kind_of_side(side),
                )
            })
        };
        Some(match &condition.timer {
            Some(check) => {
                let (left, left_kind) = match &check.timer {
                    Input::Set(Some(timer)) => (name_of(Choice::Timer, *timer), TIMER),
                    Input::Set(None) => (String::new(), -1),
                    Input::Variable(name) => (name.clone(), self.named_kind_of(name, None)),
                };
                ShownCondition {
                    left,
                    left_kind,
                    right: String::new(),
                    right_kind: -1,
                    negated: false,
                    timer_check: i32::from(check.running),
                }
            }
            None => {
                let (left, left_kind) = side(&condition.left);
                let (right, right_kind) = side(&condition.right);
                ShownCondition {
                    left,
                    left_kind,
                    right,
                    right_kind,
                    negated: condition.negated,
                    timer_check: -1,
                }
            }
        })
    }

    /// The kind of block a side of "is" shows (-1: typed, a white box).
    fn kind_of_side(&self, side: &model::Side) -> i32 {
        match side {
            model::Side::Variable(variable) => variable_kind(variable),
            model::Side::Timer(_) => TIMER,
            model::Side::Named(name) => self.named_kind_of(name, None),
            model::Side::Typed(_) => -1,
        }
    }

    /// The kind of block in block `id`'s place `slot` (-1 for none): a
    /// side of "is", what a text place holds, or a macro variable.
    fn side_kind(&self, id: usize, slot: usize) -> i32 {
        if let Some(name) = &self.named[id][slot] {
            return self.named_kind_of(name, self.values[id].get(slot));
        }
        match &self.values[id][slot] {
            Value::Side(Some(side)) => self.kind_of_side(side),
            // What a text place holds (ADR-0014).
            Value::Rich(model::TextValue::Timer { .. }) => TIMER,
            Value::Rich(model::TextValue::Join { .. }) => JOIN,
            _ => -1,
        }
    }

    /// The width of `blocks` drawn as a column (the widest, "repeat"
    /// bodies included).
    fn column_width(&self, blocks: &[usize]) -> f32 {
        blocks
            .iter()
            .map(|id| {
                let own = self.width(self.kinds[*id]);
                if holds_blocks(self.kinds[*id]) {
                    own.max(INDENT + self.column_width(&self.bodies[*id]))
                        .max(INDENT + self.column_width(&self.else_bodies[*id]))
                } else {
                    own
                }
            })
            .fold(0.0, f32::max)
    }

    /// The area the blocks cover (left, top, right, bottom), not counting
    /// the ones being dragged; `None` with no blocks.
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.stacks
            .iter()
            .filter(|stack| !stack.blocks.is_empty())
            .map(|stack| {
                (
                    stack.x,
                    stack.y,
                    stack.x + self.column_width(&stack.blocks),
                    stack.y + self.stack_height(&stack.blocks),
                )
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/canvas/places.rs"]
mod tests;
