//! Blocks inside the fields of other blocks.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    JOIN, TIMER, VARIABLE_DISPLAY, VARIABLE_PROP, VARIABLE_SCREEN, is_check,
};
use crate::controller::macros::canvas::lists::Stack;
use crate::controller::macros::canvas::sizes::CONDITION_LEFT;
use crate::controller::macros::canvas::values::{
    Value, text_value_of, variable_of, variable_value,
};
use crate::controller::macros::canvas::variables::fits;
use model::{Block, Input, Side, VariableKind};

impl Canvas {
    /// Puts block `id` (a variable or "is" block) into place `place` of
    /// block `into`, if it fits there. Returns whether it did.
    pub(crate) fn embed(&mut self, id: usize, into: usize, place: usize) -> bool {
        let kind = self.kinds[id];
        if into == id || self.deleted.get(into) != Some(&false) {
            return false;
        }
        let variable = variable_of(&self.values[id][0]);
        let condition = match self.to_block(id) {
            Block::Compare(condition) => Some(condition),
            Block::TimerCheck(check) => Some(model::Condition {
                left: None,
                right: None,
                negated: false,
                timer: Some(check),
            }),
            _ => None,
        };
        let dropped = self.to_block(id);
        // What it is as a side of "is": a variable, a timer or a macro
        // variable (ADR-0014).
        let as_side = match &dropped {
            Block::Variable(variable) => Some(Side::Variable(variable.clone())),
            Block::Timer { timer } => Some(Side::Timer(*timer)),
            Block::Named { name, .. } => Some(Side::Named(name.clone())),
            _ => None,
        };
        if place >= CONDITION_LEFT {
            let side = place - CONDITION_LEFT;
            let Value::Condition(Some(held)) = &mut self.values[into][0] else {
                return false;
            };
            // A timer, or a timer variable, into a timer check's place.
            if let Some(check) = &mut held.timer {
                check.timer = match dropped {
                    Block::Timer { timer } => Input::Set(timer),
                    Block::Named {
                        name,
                        kind: VariableKind::Timer,
                    } => Input::Variable(name),
                    _ => return false,
                };
                return true;
            }
            if as_side.is_none() {
                return false;
            }
            *(if side == 0 {
                &mut held.left
            } else {
                &mut held.right
            }) = as_side;
            return true;
        }
        // A macro variable goes over a place it fits (ADR-0014).
        if let Block::Named { name, kind } = &dropped
            && let Some(slot) = self.values[into].get(place)
            && !matches!(slot, Value::Side(_))
        {
            if !fits(slot, *kind) {
                return false;
            }
            self.named[into][place] = Some(name.clone());
            return true;
        }
        let Some(slot) = self.values[into].get_mut(place) else {
            return false;
        };
        let new = match (&*slot, kind) {
            (Value::Display(_), VARIABLE_DISPLAY)
            | (Value::Prop(_), VARIABLE_PROP)
            | (Value::Screen(_), VARIABLE_SCREEN) => variable.as_ref().map(variable_value),
            (Value::Side(_), _) => as_side.map(|side| Value::Side(Some(side))),
            (Value::Condition(_), _) if is_check(kind) => Some(Value::Condition(condition)),
            // Timers (ADR-0014): into a timer's place, or a text place.
            (Value::Timer(_), TIMER) => match &dropped {
                Block::Timer { timer } => Some(Value::Timer(*timer)),
                _ => None,
            },
            (Value::Rich(_), TIMER | JOIN) => text_value_of(&dropped).map(Value::Rich),
            _ => None,
        };
        match new {
            Some(new) => {
                *slot = new;
                // It takes the place of a macro variable there.
                self.named[into][place] = None;
                true
            }
            None => false,
        }
    }

    /// The variable or "is" block in place `place` of block `from` is
    /// pulled out: it becomes a block of its own, dragged with its top-left
    /// corner at (`x`, `y`). Returns whether there was one.
    pub(crate) fn detach(&mut self, from: usize, place: usize, x: f32, y: f32) -> bool {
        if from >= self.values.len() {
            return false;
        }
        // A macro variable over the place comes out first (ADR-0014); a
        // "set" block's own name gives a copy.
        let block = if let Some(name) = self.named[from].get_mut(place).and_then(Option::take) {
            Some(self.named_block(name, self.values[from].get(place)))
        } else if let (Value::Name(name), true) = (&self.values[from][0], place == 0) {
            let name = name.clone();
            Some(self.named_block(name, None))
        } else {
            self.take_out(from, place)
        };
        let Some(block) = block else {
            return false;
        };
        let id = self.add_block(&block);
        self.dragging = vec![Stack {
            x,
            y,
            blocks: vec![id],
        }];
        self.grab_offset = (0.0, 0.0);
        self.selected = vec![id];
        self.snap = None;
        true
    }

    /// What is in place `place` of block `from`, taken out as a block of
    /// its own.
    fn take_out(&mut self, from: usize, place: usize) -> Option<Block> {
        let side_block = |canvas: &Canvas, side: Side| match side {
            Side::Variable(variable) => Some(Block::Variable(variable)),
            Side::Timer(timer) => Some(Block::Timer { timer }),
            Side::Named(name) => Some(canvas.named_block(name, None)),
            Side::Typed(_) => None,
        };
        let values = &mut self.values[from];
        if place >= CONDITION_LEFT {
            let Value::Condition(Some(held)) = &mut values[0] else {
                return None;
            };
            // A timer check's timer (ADR-0014).
            if let Some(check) = &mut held.timer {
                return match std::mem::replace(&mut check.timer, Input::Set(None)) {
                    Input::Set(timer) => timer.map(|timer| Block::Timer { timer: Some(timer) }),
                    Input::Variable(name) => Some(Block::Named {
                        name,
                        kind: VariableKind::Timer,
                    }),
                };
            }
            let side = if place == CONDITION_LEFT {
                &mut held.left
            } else {
                &mut held.right
            };
            if matches!(side, Some(Side::Typed(_))) {
                return None;
            }
            let taken = side.take()?;
            side_block(self, taken)
        } else {
            match values.get_mut(place) {
                Some(Value::Side(side)) => {
                    if matches!(side, Some(Side::Typed(_))) {
                        return None;
                    }
                    let taken = side.take()?;
                    side_block(self, taken)
                }
                Some(Value::Condition(condition)) => {
                    condition.take().map(|condition| match condition.timer {
                        Some(check) => Block::TimerCheck(check),
                        None => Block::Compare(condition),
                    })
                }
                // Timers (ADR-0014): out of a timer's place or a text place.
                Some(Value::Timer(timer)) => timer
                    .take()
                    .map(|timer| Block::Timer { timer: Some(timer) }),
                Some(Value::Rich(text)) => match std::mem::take(text) {
                    model::TextValue::Timer { timer } => Some(Block::Timer { timer }),
                    model::TextValue::Variable { variable } => Some(Block::Named {
                        name: variable,
                        kind: VariableKind::Text,
                    }),
                    model::TextValue::Join { join } => {
                        let (left, right) = *join;
                        Some(Block::Join { left, right })
                    }
                    typed @ model::TextValue::Text(_) => {
                        *text = typed;
                        None
                    }
                },
                _ => None,
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/embedding.rs"]
mod tests;
