//! The macro's variables on the canvas (ADR-0014): "set" blocks name a
//! variable and choose its kind; round copies of it go into places, as
//! `Canvas::named` over the place's own value, or as a side of "is".

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    is_named, is_set, named_kind, set_kind, variable_kind_of,
};
use crate::controller::macros::canvas::values::{FIRST_NAME, Value, typed_side};
use model::{Block, Input, Side, TextValue, VariableKind};

/// What a "set" block of `kind` (or a round block) starts with: its
/// variable's name, and a value of its kind.
pub(crate) fn variable_values(kind: i32) -> [Value; 2] {
    if is_named(kind) {
        return [Value::Name(String::new()), Value::None];
    }
    let value = match variable_kind_of(kind) {
        Some(VariableKind::Text) => Value::Rich(TextValue::default()),
        Some(VariableKind::Number) => Value::Number("0".into()),
        Some(VariableKind::Display) => Value::Display(String::new()),
        Some(VariableKind::Prop) => Value::Prop(None),
        Some(VariableKind::Screen) => Value::Screen(None),
        Some(VariableKind::Timer) => Value::Timer(None),
        None => Value::None,
    };
    [Value::Name(FIRST_NAME.into()), value]
}

/// Whether a variable of `kind` fits a place holding `value`: numbers
/// into counts, seconds and volumes; text or numbers into text; displays,
/// props, screens and timers into their menus; any into a side of "is"
/// or "When it changes".
pub(crate) fn fits(value: &Value, kind: VariableKind) -> bool {
    match value {
        Value::Count(_) | Value::Tenths(_) | Value::Percent(_) | Value::Number(_) => {
            kind == VariableKind::Number
        }
        Value::Text(_) | Value::Rich(_) => {
            matches!(kind, VariableKind::Text | VariableKind::Number)
        }
        Value::Display(_) => kind == VariableKind::Display,
        Value::Prop(_) => kind == VariableKind::Prop,
        Value::Screen(_) => kind == VariableKind::Screen,
        Value::Timer(_) => kind == VariableKind::Timer,
        Value::Hole | Value::Side(_) => true,
        _ => false,
    }
}

/// The kind of variable a place holding `value` takes (for a name whose
/// "set" block is gone).
fn kind_for(value: Option<&Value>) -> VariableKind {
    match value {
        Some(Value::Count(_) | Value::Tenths(_) | Value::Percent(_) | Value::Number(_)) => {
            VariableKind::Number
        }
        Some(Value::Display(_)) => VariableKind::Display,
        Some(Value::Prop(_)) => VariableKind::Prop,
        Some(Value::Screen(_)) => VariableKind::Screen,
        Some(Value::Timer(_)) => VariableKind::Timer,
        _ => VariableKind::Text,
    }
}

impl Canvas {
    /// The variable named by block `id`, a "set" block or a round block.
    pub(crate) fn variable_name(&self, id: usize) -> Option<&str> {
        let kind = *self.kinds.get(id)?;
        match &self.values[id][0] {
            Value::Name(name) if is_set(kind) || is_named(kind) => Some(name),
            _ => None,
        }
    }

    /// The kind of variable `name`: as its "set" blocks say, or else its
    /// round blocks.
    pub(crate) fn kind_of_variable(&self, name: &str) -> Option<VariableKind> {
        let with = |wanted: fn(i32) -> bool| {
            (0..self.kinds.len()).find(|id| {
                !self.deleted[*id]
                    && wanted(self.kinds[*id])
                    && self.variable_name(*id) == Some(name)
            })
        };
        with(is_set)
            .or_else(|| with(is_named))
            .and_then(|id| variable_kind_of(self.kinds[id]))
    }

    /// The round block a copy of variable `name` is drawn as.
    pub(crate) fn named_kind_of(&self, name: &str, place: Option<&Value>) -> i32 {
        named_kind(
            self.kind_of_variable(name)
                .unwrap_or_else(|| kind_for(place)),
        )
    }

    /// A round block for variable `name`, taken out of a place holding
    /// `place`.
    pub(crate) fn named_block(&self, name: String, place: Option<&Value>) -> Block {
        let kind = self
            .kind_of_variable(&name)
            .unwrap_or_else(|| kind_for(place));
        Block::Named { name, kind }
    }

    /// Variable `old` is renamed `new`, everywhere it is.
    pub(crate) fn rename(&mut self, old: &str, new: &str) {
        let swap = |name: &mut String| {
            if name == old {
                *name = new.to_string();
            }
        };
        for id in 0..self.kinds.len() {
            for name in self.named[id].iter_mut().flatten() {
                swap(name);
            }
            for value in &mut self.values[id] {
                match value {
                    Value::Name(name) | Value::Side(Some(Side::Named(name))) => swap(name),
                    Value::Rich(text) => rename_in_text(text, old, new),
                    Value::Condition(Some(condition)) => {
                        for side in [&mut condition.left, &mut condition.right] {
                            if let Some(Side::Named(name)) = side {
                                swap(name);
                            }
                        }
                        if let Some(check) = &mut condition.timer
                            && let Input::Variable(name) = &mut check.timer
                        {
                            swap(name);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Block `id`'s variable becomes one of `kind`: every "set" block for
    /// it starts again with a value of that kind, and its round blocks
    /// change. Returns whether it changed.
    pub(crate) fn set_variable_kind(&mut self, id: usize, kind: VariableKind) -> bool {
        let Some(name) = self.variable_name(id).map(str::to_string) else {
            return false;
        };
        if variable_kind_of(self.kinds[id]) == Some(kind) {
            return false;
        }
        for other in 0..self.kinds.len() {
            if self.deleted[other] || self.variable_name(other) != Some(&name) {
                continue;
            }
            if is_set(self.kinds[other]) {
                self.kinds[other] = set_kind(kind);
                self.values[other][1] = variable_values(self.kinds[other])[1].clone();
                self.named[other][1] = None;
            } else {
                self.kinds[other] = named_kind(kind);
            }
        }
        true
    }

    /// A new "set" block (`id`) gets a name no other variable has.
    pub(crate) fn give_fresh_name(&mut self, id: usize) {
        let taken = |name: &str| {
            (0..self.kinds.len()).any(|other| {
                other != id && !self.deleted[other] && self.variable_name(other) == Some(name)
            })
        };
        let name = std::iter::once(FIRST_NAME.to_string())
            .chain((2..).map(|number| format!("{FIRST_NAME} {number}")))
            .find(|name| !taken(name))
            .unwrap_or_else(|| FIRST_NAME.into());
        if let Some(values) = self.values.get_mut(id) {
            values[0] = Value::Name(name);
        }
    }

    /// Text typed into side `side` (0 left, 1 right) of the "is" in block
    /// `id`'s condition. Returns whether it changed.
    pub(crate) fn type_into_condition(&mut self, id: usize, side: usize, text: &str) -> bool {
        let Some(Value::Condition(Some(condition))) =
            self.values.get_mut(id).map(|values| &mut values[0])
        else {
            return false;
        };
        if condition.timer.is_some() {
            return false;
        }
        let place = if side == 0 {
            &mut condition.left
        } else {
            &mut condition.right
        };
        if !matches!(place, None | Some(Side::Typed(_))) {
            return false;
        }
        let typed = typed_side(text);
        let changed = *place != typed;
        *place = typed;
        changed
    }
}

fn rename_in_text(text: &mut TextValue, old: &str, new: &str) {
    match text {
        TextValue::Variable { variable } if variable == old => *variable = new.to_string(),
        TextValue::Join { join } => {
            rename_in_text(&mut join.0, old, new);
            rename_in_text(&mut join.1, old, new);
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/variables.rs"]
mod tests;
