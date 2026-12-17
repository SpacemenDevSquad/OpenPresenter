//! Blocks inside the fields of other blocks.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    JOIN, TIMER, VARIABLE_DISPLAY, VARIABLE_PROP, VARIABLE_SCREEN, is_check, is_variable,
};
use crate::controller::macros::canvas::lists::Stack;
use crate::controller::macros::canvas::sizes::CONDITION_LEFT;
use crate::controller::macros::canvas::values::{
    Value, text_value_of, variable_of, variable_value,
};
use model::Block;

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
        if place >= CONDITION_LEFT {
            let side = place - CONDITION_LEFT;
            // A timer into a timer check's place.
            if let (Value::Condition(Some(held)), Block::TimerName { name }) =
                (&mut self.values[into][0], &dropped)
                && let Some(check) = &mut held.timer
            {
                check.timer = Some(name.clone());
                return true;
            }
            if let (Value::Condition(Some(held)), Some(variable)) =
                (&mut self.values[into][0], variable)
                && held.timer.is_none()
            {
                *(if side == 0 {
                    &mut held.left
                } else {
                    &mut held.right
                }) = Some(variable);
                return true;
            }
            return false;
        }
        let Some(slot) = self.values[into].get_mut(place) else {
            return false;
        };
        let new = match (&*slot, kind) {
            (Value::Display(_), VARIABLE_DISPLAY)
            | (Value::Prop(_), VARIABLE_PROP)
            | (Value::Screen(_), VARIABLE_SCREEN) => variable.as_ref().map(variable_value),
            (Value::Side(_), _) if is_variable(kind) => Some(Value::Side(variable)),
            (Value::Condition(_), _) if is_check(kind) => Some(Value::Condition(condition)),
            // Timers (ADR-0014): into a timer's place, or a text place.
            (Value::Timer(_), TIMER) => match &dropped {
                Block::TimerName { name } => Some(Value::Timer(Some(name.clone()))),
                _ => None,
            },
            (Value::Rich(_), TIMER | JOIN) => text_value_of(&dropped).map(Value::Rich),
            _ => None,
        };
        match new {
            Some(new) => {
                *slot = new;
                true
            }
            None => false,
        }
    }

    /// The variable or "is" block in place `place` of block `from` is
    /// pulled out: it becomes a block of its own, dragged with its top-left
    /// corner at (`x`, `y`). Returns whether there was one.
    pub(crate) fn detach(&mut self, from: usize, place: usize, x: f32, y: f32) -> bool {
        let Some(values) = self.values.get_mut(from) else {
            return false;
        };
        let block = if place >= CONDITION_LEFT {
            let Value::Condition(Some(held)) = &mut values[0] else {
                return false;
            };
            // A timer check's timer (ADR-0014).
            if let Some(check) = &mut held.timer {
                check.timer.take().map(|name| Block::TimerName { name })
            } else {
                let side = if place == CONDITION_LEFT {
                    &mut held.left
                } else {
                    &mut held.right
                };
                side.take().map(Block::Variable)
            }
        } else {
            let name = match &values[0] {
                Value::Text(name) => name.clone(),
                _ => String::new(),
            };
            match values.get_mut(place) {
                Some(Value::Side(side)) => side.take().map(Block::Variable),
                Some(Value::Condition(condition)) => {
                    condition.take().map(|condition| match condition.timer {
                        Some(check) => Block::TimerCheck(check),
                        None => Block::Compare(condition),
                    })
                }
                // Timers (ADR-0014): out of a timer's place or a text place.
                Some(Value::Timer(timer)) => timer.take().map(|name| Block::TimerName { name }),
                Some(Value::Rich(text)) => match std::mem::take(text) {
                    model::TextValue::Timer { timer } => Some(Block::TimerName { name: timer }),
                    model::TextValue::Join { join } => {
                        let (left, right) = *join;
                        Some(Block::Join { left, right })
                    }
                    typed @ model::TextValue::Text(_) => {
                        *text = typed;
                        None
                    }
                },
                // "create timer": a copy of its timer, which stays.
                Some(Value::TimerSource) => Some(Block::TimerName { name }),
                _ => None,
            }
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
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/embedding.rs"]
mod tests;
