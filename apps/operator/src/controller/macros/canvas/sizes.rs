//! How large blocks are drawn.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    CREATE_TIMER, IF, IF_ELSE, REPEAT, WHEN_MACRO_RUNS, WHEN_TIMER_ENDS, is_check, is_reporter,
};

/// The height of a variable (round) and an "is" block (pointed ends).
const VALUE_HEIGHT: f32 = 40.0;

/// An "if … else" block's middle bar (with "else").
pub(crate) const ELSE_BAR: f32 = 40.0;

/// A block's height, without the tab under it.
pub(crate) const BLOCK_HEIGHT: f32 = 48.0;

/// A hat block's height, its dome included.
const HAT_HEIGHT: f32 = 64.0;

/// A "repeat" block's bottom bar, and the room an empty body takes.
const REPEAT_FOOT: f32 = 24.0;

pub(crate) const EMPTY_BODY: f32 = 24.0;

/// How far a "repeat" block's body sits in from its left edge.
pub(crate) const INDENT: f32 = 16.0;

/// How close (in canvas units) a dragged stack has to come to snap on.
pub(crate) const SNAP_DISTANCE: f32 = 32.0;

/// About how wide a block is, until the window says (it sizes blocks to
/// their words).
pub(crate) const BLOCK_WIDTH: f32 = 200.0;

impl Canvas {
    /// How wide a block of `kind` is drawn.
    pub(crate) fn width(&self, kind: i32) -> f32 {
        usize::try_from(kind)
            .ok()
            .and_then(|index| self.widths.get(index).copied())
            .filter(|width| *width > 0.0)
            .unwrap_or(BLOCK_WIDTH)
    }

    /// Block `id`'s height (a "repeat" block's with its body).
    pub(crate) fn height(&self, id: usize) -> f32 {
        match self.kinds[id] {
            WHEN_MACRO_RUNS | WHEN_TIMER_ENDS | CREATE_TIMER => HAT_HEIGHT,
            REPEAT | IF => BLOCK_HEIGHT + self.body_height(id) + REPEAT_FOOT,
            IF_ELSE => {
                BLOCK_HEIGHT + self.body_height(id) + ELSE_BAR + self.else_height(id) + REPEAT_FOOT
            }
            kind if is_reporter(kind) || is_check(kind) => VALUE_HEIGHT,
            _ => BLOCK_HEIGHT,
        }
    }

    /// The room the stack inside a block shaped like a C takes.
    pub(crate) fn body_height(&self, id: usize) -> f32 {
        if self.bodies[id].is_empty() {
            EMPTY_BODY
        } else {
            self.stack_height(&self.bodies[id])
        }
    }

    /// The room an "if … else" block's second stack takes.
    pub(crate) fn else_height(&self, id: usize) -> f32 {
        if self.else_bodies[id].is_empty() {
            EMPTY_BODY
        } else {
            self.stack_height(&self.else_bodies[id])
        }
    }

    pub(crate) fn stack_height(&self, blocks: &[usize]) -> f32 {
        blocks.iter().map(|id| self.height(*id)).sum()
    }
}

/// Places in a block, as the window numbers them: 0 and 1 are its own
/// places; 10 and 11 the left and right sides of the "is" block in an
/// "if"'s condition.
pub(crate) const CONDITION_LEFT: usize = 10;
