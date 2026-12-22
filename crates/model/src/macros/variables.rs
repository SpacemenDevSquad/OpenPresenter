//! A macro's own variables (ADR-0014): named values a "set" block gives,
//! dropped as round blocks into the places of other blocks.

use crate::macros::blocks::{ScreenChoice, TextValue, Variable};
use serde::{Deserialize, Serialize};

/// What a place of a block holds: a value of its own, or a macro variable
/// (by name), whose value it takes when the block runs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Input<T> {
    /// Typed, or chosen from a menu.
    Set(T),
    /// A macro variable's name.
    Variable(String),
}

impl<T> From<T> for Input<T> {
    fn from(value: T) -> Self {
        Self::Set(value)
    }
}

impl From<&str> for Input<String> {
    fn from(text: &str) -> Self {
        Self::Set(text.into())
    }
}

impl<T: Default> Default for Input<T> {
    fn default() -> Self {
        Self::Set(T::default())
    }
}

/// What kind of value a macro variable holds: chosen in its "set" block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VariableKind {
    /// Text (typed, a timer's time, or joined).
    Text,
    /// A number, such as a count, seconds or a volume.
    Number,
    /// A display, by label.
    Display,
    /// A prop of the library.
    Prop,
    /// A screen, or the default look.
    Screen,
    /// A timer of the library.
    Timer,
}

impl VariableKind {
    /// Every kind, in the order the "set" block's menu lists them.
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::Number,
        Self::Display,
        Self::Prop,
        Self::Screen,
        Self::Timer,
    ];
}

/// What a "set" block gives its variable: a value of the variable's kind.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VariableValue {
    /// Text, which can hold timers, joins and other variables.
    Text(TextValue),
    /// A number as typed ("3", "2.5", "-1").
    Number(Input<String>),
    /// A display's label (empty: none chosen).
    Display(Input<String>),
    /// A prop, by id (`None`: none chosen).
    Prop(Input<Option<i64>>),
    /// A screen (`None`: none chosen).
    Screen(Input<Option<ScreenChoice>>),
    /// A timer, by id (`None`: none chosen).
    Timer(Input<Option<i64>>),
}

impl VariableValue {
    /// What a new "set" block of `kind` gives: nothing typed or chosen.
    pub fn blank(kind: VariableKind) -> Self {
        match kind {
            VariableKind::Text => Self::Text(TextValue::default()),
            VariableKind::Number => Self::Number(Input::Set("0".into())),
            VariableKind::Display => Self::Display(Input::default()),
            VariableKind::Prop => Self::Prop(Input::default()),
            VariableKind::Screen => Self::Screen(Input::default()),
            VariableKind::Timer => Self::Timer(Input::default()),
        }
    }

    /// The kind of variable it is for.
    pub fn kind(&self) -> VariableKind {
        match self {
            Self::Text(_) => VariableKind::Text,
            Self::Number(_) => VariableKind::Number,
            Self::Display(_) => VariableKind::Display,
            Self::Prop(_) => VariableKind::Prop,
            Self::Screen(_) => VariableKind::Screen,
            Self::Timer(_) => VariableKind::Timer,
        }
    }
}

/// A side of "is" (ADR-0014): a display, prop or screen, a timer, a macro
/// variable, or a value typed in ("(count) is 3").
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    /// A display, prop or screen dropped in.
    Variable(Variable),
    /// A timer of the library dropped in (`None`: none chosen).
    Timer(Option<i64>),
    /// A macro variable, by name.
    Named(String),
    /// Typed text or a number.
    Typed(String),
}
