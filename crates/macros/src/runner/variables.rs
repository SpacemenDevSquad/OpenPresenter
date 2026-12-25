//! A run's variables (ADR-0014): what "set" blocks gave them, and the
//! places of blocks that take their values. Each run starts with every
//! variable blank.

use model::{Input, ScreenChoice, TextValue, VariableValue};
use std::collections::HashMap;

/// What a variable holds once set.
#[derive(Debug, Clone, PartialEq)]
pub enum Held {
    /// Text; a timer in it keeps counting where it is shown.
    Text(TextValue),
    /// A number.
    Number(f64),
    /// A display, by label.
    Display(String),
    /// A prop, by id.
    Prop(i64),
    /// A screen.
    Screen(ScreenChoice),
    /// A timer, by id.
    Timer(i64),
}

/// The variables of one run, by name. A missing one is blank.
#[derive(Debug, Default)]
pub struct Variables(HashMap<String, Held>);

impl Variables {
    /// What variable `name` holds (`None`: blank).
    pub(crate) fn get(&self, name: &str) -> Option<&Held> {
        self.0.get(name)
    }

    /// A "set" block runs: variable `name` takes `value`. Returns whether
    /// it changed.
    pub(crate) fn set(&mut self, name: &str, value: &VariableValue) -> bool {
        let new = self.value_of(value);
        if self.0.get(name) == new.as_ref() {
            return false;
        }
        match new {
            Some(held) => self.0.insert(name.to_string(), held),
            None => self.0.remove(name),
        };
        true
    }

    fn value_of(&self, value: &VariableValue) -> Option<Held> {
        match value {
            VariableValue::Text(text) => Some(Held::Text(self.text(text))),
            VariableValue::Number(number) => self.number(number).map(Held::Number),
            VariableValue::Display(display) => Some(self.display(display))
                .filter(|label| !label.is_empty())
                .map(Held::Display),
            VariableValue::Prop(prop) => self.prop(prop).map(Held::Prop),
            VariableValue::Screen(screen) => self.screen(screen).map(Held::Screen),
            VariableValue::Timer(timer) => self.timer(timer).map(Held::Timer),
        }
    }

    /// A number place: typed, or a variable's number (or text that reads
    /// as one). `None` when blank or not a number.
    pub(crate) fn number(&self, input: &Input<String>) -> Option<f64> {
        match input {
            Input::Set(text) => parse_number(text),
            Input::Variable(name) => match self.get(name)? {
                Held::Number(number) => Some(*number),
                Held::Text(text) => parse_number(&plain_text(text)),
                _ => None,
            },
        }
    }

    /// A count, seconds or percent place: its own value, or a variable's
    /// number turned into one (`scale` steps per unit, rounded, from 0 to
    /// `most`).
    pub(crate) fn whole(&self, input: &Input<u32>, scale: f64, most: u32) -> Option<u32> {
        match input {
            Input::Set(value) => Some(*value),
            Input::Variable(name) => {
                let number = self.number(&Input::Variable(name.clone()))?;
                Some((number * scale).round().clamp(0.0, f64::from(most)) as u32)
            }
        }
    }

    /// A display place: its label, or a variable's ("" when blank).
    pub(crate) fn display(&self, input: &Input<String>) -> String {
        match input {
            Input::Set(label) => label.clone(),
            Input::Variable(name) => match self.get(name) {
                Some(Held::Display(label)) => label.clone(),
                _ => String::new(),
            },
        }
    }

    /// A prop place.
    pub(crate) fn prop(&self, input: &Input<Option<i64>>) -> Option<i64> {
        match input {
            Input::Set(prop) => *prop,
            Input::Variable(name) => match self.get(name)? {
                Held::Prop(prop) => Some(*prop),
                _ => None,
            },
        }
    }

    /// A screen place.
    pub(crate) fn screen(&self, input: &Input<Option<ScreenChoice>>) -> Option<ScreenChoice> {
        match input {
            Input::Set(screen) => *screen,
            Input::Variable(name) => match self.get(name)? {
                Held::Screen(screen) => Some(*screen),
                _ => None,
            },
        }
    }

    /// A timer place.
    pub(crate) fn timer(&self, input: &Input<Option<i64>>) -> Option<i64> {
        match input {
            Input::Set(timer) => *timer,
            Input::Variable(name) => match self.get(name)? {
                Held::Timer(timer) => Some(*timer),
                _ => None,
            },
        }
    }

    /// A plain text place (a class name, a time to add): its text, or a
    /// variable's text or number ("" when blank).
    pub(crate) fn plain(&self, input: &Input<String>) -> String {
        match input {
            Input::Set(text) => text.clone(),
            Input::Variable(name) => match self.get(name) {
                Some(Held::Text(text)) => plain_text(text),
                Some(Held::Number(number)) => number_text(*number),
                _ => String::new(),
            },
        }
    }

    /// Text with each variable in it replaced by what it holds (a blank
    /// one, or one that isn't text or a number, by nothing).
    pub(crate) fn text(&self, text: &TextValue) -> TextValue {
        match text {
            TextValue::Variable { variable } => match self.get(variable) {
                Some(Held::Text(held)) => held.clone(),
                Some(Held::Number(number)) => TextValue::Text(number_text(*number)),
                _ => TextValue::default(),
            },
            TextValue::Join { join } => TextValue::Join {
                join: Box::new((self.text(&join.0), self.text(&join.1))),
            },
            TextValue::Text(_) | TextValue::Timer { .. } => text.clone(),
        }
    }
}

/// A number as typed ("3", " 2.5 "); `None` if it isn't one.
pub(crate) fn parse_number(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

/// A number as text: "3", "2.5", "-1".
pub(crate) fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

/// Text's typed parts, one after the other (timers left out).
pub(crate) fn plain_text(text: &TextValue) -> String {
    match text {
        TextValue::Text(text) => text.clone(),
        TextValue::Join { join } => plain_text(&join.0) + &plain_text(&join.1),
        TextValue::Timer { .. } | TextValue::Variable { .. } => String::new(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runner/variables.rs"]
mod tests;
