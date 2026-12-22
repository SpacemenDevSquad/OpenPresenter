//! Macros shared between libraries as `.opm` files (ADR-0014).

use crate::macros::blocks::{Block, Condition, ScreenChoice, TextValue, Variable};
use crate::macros::macro_definition::Macro;
use crate::macros::variables::{Input, Side, VariableValue};

impl Macro {
    /// This macro as it arrives in another library: its choices of prop,
    /// screen, timer and macro to start are cleared, since those name
    /// things in the library it came from. Display names and class names are kept:
    /// they are plain words. It is not pinned and has no hotkey, so it
    /// can't clash with this library's own.
    pub fn imported(mut self) -> Self {
        for stack in &mut self.stacks {
            clear_choices(&mut stack.blocks);
        }
        self.pinned = false;
        self.hotkey = None;
        self
    }
}

fn clear_choices(blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::StartMacro { macro_id } | Block::StartMacroAndWait { macro_id } => {
                *macro_id = None;
            }
            Block::ShowPropOn { prop, .. }
            | Block::ShowProp { prop }
            | Block::HidePropFrom { prop, .. }
            | Block::HideProp { prop } => clear_id(prop),
            Block::SetScreen { screen, .. } => clear_input_screen(screen),
            Block::Timer { timer } | Block::WhenTimerEnds { timer } => *timer = None,
            Block::StartTimer { timer }
            | Block::StopTimer { timer }
            | Block::ResetTimer { timer }
            | Block::AddTime { timer, .. } => clear_id(timer),
            Block::TimerCheck(check) => clear_id(&mut check.timer),
            // A variable's name is a plain word: kept.
            Block::SetVariable { value, .. } => match value {
                VariableValue::Text(text) => clear_text(text),
                VariableValue::Prop(prop) => clear_id(prop),
                VariableValue::Timer(timer) => clear_id(timer),
                VariableValue::Screen(screen) => clear_input_screen(screen),
                VariableValue::Number(_) | VariableValue::Display(_) => {}
            },
            Block::SetClassText { text, .. } => clear_text(text),
            Block::Join { left, right } => {
                clear_text(left);
                clear_text(right);
            }
            Block::Variable(variable) => clear_variable(variable),
            Block::Compare(condition) => clear_condition(condition),
            Block::Repeat { body, .. } => clear_choices(body),
            Block::If { condition, body } => {
                if let Some(condition) = condition {
                    clear_condition(condition);
                }
                clear_choices(body);
            }
            Block::IfElse {
                condition,
                body,
                else_body,
            } => {
                if let Some(condition) = condition {
                    clear_condition(condition);
                }
                clear_choices(body);
                clear_choices(else_body);
            }
            _ => {}
        }
    }
}

fn clear_condition(condition: &mut Condition) {
    if let Some(check) = &mut condition.timer {
        clear_id(&mut check.timer);
    }
    for side in [&mut condition.left, &mut condition.right]
        .into_iter()
        .flatten()
    {
        match side {
            Side::Variable(variable) => clear_variable(variable),
            Side::Timer(timer) => *timer = None,
            Side::Named(_) | Side::Typed(_) => {}
        }
    }
}

/// A prop or timer chosen in a place; a variable there is kept.
fn clear_id(input: &mut Input<Option<i64>>) {
    if let Input::Set(chosen) = input {
        *chosen = None;
    }
}

fn clear_input_screen(input: &mut Input<Option<ScreenChoice>>) {
    if let Input::Set(screen) = input {
        clear_screen(screen);
    }
}

fn clear_variable(variable: &mut Variable) {
    match variable {
        Variable::Prop(prop) => *prop = None,
        Variable::Screen(screen) => clear_screen(screen),
        Variable::Display(_) => {}
    }
}

fn clear_text(text: &mut TextValue) {
    match text {
        TextValue::Text(_) | TextValue::Variable { .. } => {}
        TextValue::Timer { timer } => *timer = None,
        TextValue::Join { join } => {
            clear_text(&mut join.0);
            clear_text(&mut join.1);
        }
    }
}

/// "Default screen" names nothing in the library, so it stays.
fn clear_screen(screen: &mut Option<ScreenChoice>) {
    if matches!(screen, Some(ScreenChoice::Screen(_))) {
        *screen = None;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macros/sharing.rs"]
mod tests;
