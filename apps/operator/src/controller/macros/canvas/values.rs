//! The values in a block's fields.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    ADD_TIME, BACK, BACK_DECKS, BLACK_DISPLAY, CLEAR_DISPLAY, COUNT_FOR, COUNT_FOR_KEEP,
    COUNT_UNTIL, COUNT_UNTIL_KEEP, CREATE_TIMER, FORWARD, FORWARD_DECKS, HIDE_CLASS, HIDE_PROP,
    HIDE_PROP_FROM, IF, IF_ELSE, IS, IS_NOT, JOIN, PAUSE_TIMER, REPEAT, RESUME_TIMER,
    SET_CLASS_TEXT, SET_MONITOR_VOLUME, SET_OUTPUT_VOLUME, SET_SCREEN, SET_SLIDE_VOLUME,
    SHOW_CLASS, SHOW_PROP, SHOW_PROP_ON, START_MACRO, START_MACRO_AND_WAIT, STOP_TIMER, TIMER,
    TIMER_DONE, TIMER_RUNNING, VARIABLE_DISPLAY, VARIABLE_PROP, VARIABLE_SCREEN, WAIT,
    WHEN_TIMER_ENDS, is_check, is_reporter,
};
use crate::controller::macros::canvas::lists::Stack;
use model::Block;

/// What a block holds in one of its two places besides its words: a
/// count, a time, or a display, macro or prop chosen from a menu.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    None,
    /// Slides or times.
    Count(u32),
    /// Tenths of a second.
    Tenths(u32),
    /// A volume, in percent from 0 to 100 (ADR-0014).
    Percent(u32),
    /// A timer's place: its name, once one is dropped in (ADR-0014).
    Timer(Option<String>),
    /// A text place that also takes a timer or a "join" (ADR-0014).
    Rich(model::TextValue),
    /// "create timer"'s timer, to drag copies out of (named by the
    /// block's first place).
    TimerSource,
    /// A display's label (empty: none chosen).
    Display(String),
    /// A macro's id (ADR-0014).
    Macro(Option<i64>),
    /// A prop's id (ADR-0014).
    Prop(Option<i64>),
    /// A screen, or the default look (ADR-0014).
    Screen(Option<model::ScreenChoice>),
    /// Text typed in: a class name, or what text boxes show (ADR-0014).
    Text(String),
    /// A side of "is": a variable dropped in, if any (ADR-0014).
    Side(Option<model::Variable>),
    /// An "if"'s condition: an "is" block dropped in, if any.
    Condition(Option<model::Condition>),
}

/// What a menu chooses: a macro or a prop (shown by name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    Macro,
    Prop,
    Screen,
}

/// What a block of `kind` holds as it comes out of the palette, in its
/// two places.
pub(crate) fn default_value(kind: i32) -> [Value; 2] {
    match kind {
        FORWARD | BACK => [Value::Count(1), Value::None],
        REPEAT => [Value::Count(3), Value::None],
        WAIT => [Value::Tenths(10), Value::None],
        BLACK_DISPLAY | CLEAR_DISPLAY => [Value::Display(String::new()), Value::None],
        START_MACRO | START_MACRO_AND_WAIT => [Value::Macro(None), Value::None],
        SHOW_PROP_ON | HIDE_PROP_FROM => [Value::Prop(None), Value::Display(String::new())],
        SHOW_PROP | HIDE_PROP => [Value::Prop(None), Value::None],
        FORWARD_DECKS | BACK_DECKS => [Value::Count(1), Value::None],
        SET_SCREEN => [Value::Display(String::new()), Value::Screen(None)],
        SET_CLASS_TEXT => [
            Value::Text(String::new()),
            Value::Rich(model::TextValue::default()),
        ],
        CREATE_TIMER => [Value::Text("timer".into()), Value::TimerSource],
        TIMER => [Value::Text(String::new()), Value::None],
        JOIN => [
            Value::Rich(model::TextValue::default()),
            Value::Rich(model::TextValue::default()),
        ],
        COUNT_FOR | COUNT_FOR_KEEP => [Value::Timer(None), Value::Text("5:00".into())],
        COUNT_UNTIL | COUNT_UNTIL_KEEP => [Value::Timer(None), Value::Text("11:00 AM".into())],
        STOP_TIMER | PAUSE_TIMER | RESUME_TIMER | WHEN_TIMER_ENDS | TIMER_DONE | TIMER_RUNNING => {
            [Value::Timer(None), Value::None]
        }
        ADD_TIME => [Value::Text("1:00".into()), Value::Timer(None)],
        HIDE_CLASS | SHOW_CLASS => [Value::Text(String::new()), Value::None],
        VARIABLE_DISPLAY => [Value::Display(String::new()), Value::None],
        VARIABLE_PROP => [Value::Prop(None), Value::None],
        VARIABLE_SCREEN => [Value::Screen(None), Value::None],
        IS | IS_NOT => [Value::Side(None), Value::Side(None)],
        IF | IF_ELSE => [Value::Condition(None), Value::None],
        SET_OUTPUT_VOLUME | SET_MONITOR_VOLUME | SET_SLIDE_VOLUME => {
            [Value::Percent(100), Value::None]
        }
        _ => [Value::None, Value::None],
    }
}

/// The most slides, times or seconds a block takes.
const MOST_COUNT: u32 = 999;

const MOST_TENTHS: u32 = 36_000;

impl Canvas {
    /// Block `id`'s value in place `slot` as it shows it: "3", "0.5", a
    /// display's label, a macro's or prop's name, or "" (no value, or
    /// nothing chosen yet).
    pub(crate) fn value_text(
        &self,
        id: usize,
        slot: usize,
        name_of: &dyn Fn(Choice, i64) -> String,
        display_name: &dyn Fn(&str) -> String,
    ) -> String {
        match &self.values[id][slot] {
            Value::None | Value::Macro(None) | Value::Prop(None) => String::new(),
            Value::Count(count) | Value::Percent(count) => count.to_string(),
            Value::Timer(timer) => timer.clone().unwrap_or_default(),
            Value::Rich(text) => rich_text(text),
            Value::TimerSource => match &self.values[id][0] {
                Value::Text(name) => name.clone(),
                _ => String::new(),
            },
            Value::Tenths(tenths) => tenths_text(*tenths),
            Value::Display(display) if display.is_empty() => String::new(),
            Value::Display(display) => display_name(display),
            Value::Macro(Some(chosen)) => name_of(Choice::Macro, *chosen),
            Value::Prop(Some(chosen)) => name_of(Choice::Prop, *chosen),
            Value::Screen(None) => String::new(),
            Value::Screen(Some(model::ScreenChoice::Default)) => "Default".into(),
            Value::Screen(Some(model::ScreenChoice::Screen(chosen))) => {
                name_of(Choice::Screen, *chosen)
            }
            Value::Text(text) => text.clone(),
            Value::Side(Some(side)) => variable_text(side, name_of, display_name),
            Value::Side(None) | Value::Condition(_) => String::new(),
        }
    }

    /// The block being dragged, if it is one variable or "is" block that
    /// can go into another block's place: its kind and top-left corner,
    /// for the window to see which place it is over.
    pub(crate) fn dragged_value(&self) -> Option<(i32, f32, f32)> {
        let [Stack { x, y, blocks }] = self.dragging.as_slice() else {
            return None;
        };
        let [id] = blocks.as_slice() else {
            return None;
        };
        let kind = self.kinds[*id];
        (is_reporter(kind) || is_check(kind)).then_some((kind, *x, *y))
    }

    /// A value typed into block `id`: a number of slides or times (1 to
    /// 999), or seconds to one decimal (0.1 to 3600). Something that isn't
    /// a number keeps the old value. Returns whether it changed.
    pub(crate) fn set_value(&mut self, id: usize, slot: usize, text: &str) -> bool {
        let Some(old) = self
            .values
            .get(id)
            .and_then(|values| values.get(slot))
            .cloned()
        else {
            return false;
        };
        let new = match old {
            Value::Count(_) => match text.trim().parse::<f64>() {
                Ok(number) if number.is_finite() => {
                    Value::Count((number.round() as i64).clamp(1, i64::from(MOST_COUNT)) as u32)
                }
                _ => old.clone(),
            },
            Value::Percent(_) => match text.trim().trim_end_matches('%').trim().parse::<f64>() {
                Ok(number) if number.is_finite() => {
                    Value::Percent((number.round() as i64).clamp(0, 100) as u32)
                }
                _ => old.clone(),
            },
            Value::Tenths(_) => match text.trim().parse::<f64>() {
                Ok(seconds) if seconds.is_finite() => Value::Tenths(
                    ((seconds * 10.0).round() as i64).clamp(1, i64::from(MOST_TENTHS)) as u32,
                ),
                _ => old.clone(),
            },
            Value::Text(_) => Value::Text(text.trim().to_string()),
            Value::Rich(model::TextValue::Text(_)) => {
                Value::Rich(model::TextValue::Text(text.trim().to_string()))
            }
            Value::Rich(_) | Value::Timer(_) | Value::TimerSource => old.clone(),
            Value::Side(_) | Value::Condition(_) => old.clone(),
            Value::None
            | Value::Display(_)
            | Value::Macro(_)
            | Value::Prop(_)
            | Value::Screen(_) => old.clone(),
        };
        self.values[id][slot] = new.clone();
        // A timer renamed: its copies follow (ADR-0014).
        if self.kinds[id] == CREATE_TIMER
            && slot == 0
            && let (Value::Text(before), Value::Text(after)) = (&old, &new)
            && before != after
        {
            self.rename_timer(before, after);
        }
        new != old
    }

    /// What block `id` chooses in place `slot` from a menu: a display
    /// (`None` here), a macro or a prop; `None` outside, if it chooses
    /// nothing there.
    pub(crate) fn menu_of(&self, id: usize, slot: usize) -> Option<Option<Choice>> {
        match self.values.get(id)?.get(slot)? {
            Value::Display(_) => Some(None),
            Value::Macro(_) => Some(Some(Choice::Macro)),
            Value::Prop(_) => Some(Some(Choice::Prop)),
            Value::Screen(_) => Some(Some(Choice::Screen)),
            _ => None,
        }
    }

    /// `chosen` was picked from block `id`'s menu in place `slot` (of the
    /// same kind as what is there). Returns whether it changed.
    pub(crate) fn set_choice(&mut self, id: usize, slot: usize, chosen: Value) -> bool {
        let Some(old) = self
            .values
            .get_mut(id)
            .and_then(|values| values.get_mut(slot))
        else {
            return false;
        };
        let same_kind = std::mem::discriminant(old) == std::mem::discriminant(&chosen);
        if !same_kind || *old == chosen {
            return false;
        }
        *old = chosen;
        true
    }

    /// Timer `before` is now called `after` (its "create timer" block was
    /// renamed): every block of this macro using it follows (ADR-0014).
    fn rename_timer(&mut self, before: &str, after: &str) {
        let name = |timer: &mut Option<String>| {
            if timer.as_deref() == Some(before) {
                *timer = Some(after.to_string());
            }
        };
        for (id, values) in self.values.iter_mut().enumerate() {
            for value in values.iter_mut() {
                match value {
                    Value::Timer(timer) => name(timer),
                    Value::Rich(text) => renamed_text(text, before, after),
                    Value::Condition(Some(condition)) => {
                        if let Some(check) = &mut condition.timer {
                            name(&mut check.timer);
                        }
                    }
                    Value::Text(text) if self.kinds[id] == TIMER && text == before => {
                        *text = after.to_string();
                    }
                    _ => {}
                }
            }
        }
    }
}

/// What a timer or "join" block puts into a text place (ADR-0014).
pub(crate) fn text_value_of(block: &Block) -> Option<model::TextValue> {
    match block {
        Block::TimerName { name } => Some(model::TextValue::Timer {
            timer: name.clone(),
        }),
        Block::Join { left, right } => Some(model::TextValue::Join {
            join: Box::new((left.clone(), right.clone())),
        }),
        _ => None,
    }
}

/// What a text place shows: its text, a timer's name, or "join" and its
/// parts.
fn rich_text(text: &model::TextValue) -> String {
    match text {
        model::TextValue::Text(text) => text.clone(),
        model::TextValue::Timer { timer } => timer.clone(),
        model::TextValue::Join { join } => {
            format!("join {} {}", rich_text(&join.0), rich_text(&join.1))
        }
    }
}

/// `text` with timer `before` called `after`.
fn renamed_text(text: &mut model::TextValue, before: &str, after: &str) {
    match text {
        model::TextValue::Text(_) => {}
        model::TextValue::Timer { timer } => {
            if timer == before {
                *timer = after.to_string();
            }
        }
        model::TextValue::Join { join } => {
            renamed_text(&mut join.0, before, after);
            renamed_text(&mut join.1, before, after);
        }
    }
}

/// A variable block's place holding `variable`.
pub(crate) fn variable_value(variable: &model::Variable) -> Value {
    match variable {
        model::Variable::Display(display) => Value::Display(display.clone()),
        model::Variable::Prop(prop) => Value::Prop(*prop),
        model::Variable::Screen(screen) => Value::Screen(*screen),
    }
}

/// The variable a variable block's place holds.
pub(crate) fn variable_of(value: &Value) -> Option<model::Variable> {
    match value {
        Value::Display(display) => Some(model::Variable::Display(display.clone())),
        Value::Prop(prop) => Some(model::Variable::Prop(*prop)),
        Value::Screen(screen) => Some(model::Variable::Screen(*screen)),
        _ => None,
    }
}

/// A variable as a block shows it: a display's label, a prop's or
/// screen's name ("" when none is chosen).
pub(crate) fn variable_text(
    variable: &model::Variable,
    name_of: &dyn Fn(Choice, i64) -> String,
    display_name: &dyn Fn(&str) -> String,
) -> String {
    match variable {
        model::Variable::Display(display) if display.is_empty() => String::new(),
        model::Variable::Display(display) => display_name(display),
        model::Variable::Prop(Some(prop)) => name_of(Choice::Prop, *prop),
        model::Variable::Screen(Some(model::ScreenChoice::Default)) => "Default".into(),
        model::Variable::Screen(Some(model::ScreenChoice::Screen(screen))) => {
            name_of(Choice::Screen, *screen)
        }
        model::Variable::Prop(None) | model::Variable::Screen(None) => String::new(),
    }
}

/// Tenths of a second as a block shows them: "1", "0.5", "2.5".
fn tenths_text(tenths: u32) -> String {
    if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/macros/canvas/values.rs"]
mod tests;
