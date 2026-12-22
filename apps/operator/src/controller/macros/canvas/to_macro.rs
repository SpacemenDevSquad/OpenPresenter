//! Turning the blocks back into a macro.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    ADD_TIME, BACK, BACK_DECKS, BLACK, BLACK_DISPLAY, CLEAR, CLEAR_DISPLAY, END_MACRO, FORWARD,
    FORWARD_DECKS, HIDE_ALL_PROPS, HIDE_CLASS, HIDE_PROP, HIDE_PROP_FROM, IF, IF_ELSE, IS, IS_NOT,
    JOIN, REPEAT, RESET_TIMER, SET_CLASS_TEXT, SET_MONITOR_VOLUME, SET_OUTPUT_VOLUME, SET_SCREEN,
    SET_SLIDE_VOLUME, SHOW_CLASS, SHOW_PROP, SHOW_PROP_ON, START_MACRO, START_MACRO_AND_WAIT,
    START_TIMER, STOP_TIMER, TIMER, TIMER_DONE, TIMER_RUNNING, VARIABLE_DISPLAY, VARIABLE_PROP,
    VARIABLE_SCREEN, WAIT, WHEN_CHANGES, WHEN_TIMER_ENDS, is_named, is_set, variable_kind_of,
};
use crate::controller::macros::canvas::values::{Value, variable_of};
use model::{Block, Input};

impl Canvas {
    /// The blocks as a macro keeps them (not the ones being dragged).
    pub(crate) fn to_stacks(&self) -> Vec<model::BlockStack> {
        self.stacks
            .iter()
            .map(|stack| model::BlockStack {
                x: stack.x.round() as i32,
                y: stack.y.round() as i32,
                blocks: stack.blocks.iter().map(|id| self.to_block(*id)).collect(),
            })
            .collect()
    }

    /// Place `slot` of block `id` as a macro keeps it: the macro variable
    /// dropped over it, or `value`, its own.
    fn input<T>(&self, id: usize, slot: usize, value: T) -> Input<T> {
        match &self.named[id][slot] {
            Some(name) => Input::Variable(name.clone()),
            None => Input::Set(value),
        }
    }

    /// Block `id` (and its body) as a macro keeps it.
    pub(crate) fn to_block(&self, id: usize) -> Block {
        let count = || {
            self.input(
                id,
                0,
                match self.values[id][0] {
                    Value::Count(count) => count,
                    _ => 1,
                },
            )
        };
        let display_in = |slot: usize| {
            self.input(
                id,
                slot,
                match &self.values[id][slot] {
                    Value::Display(display) => display.clone(),
                    _ => String::new(),
                },
            )
        };
        let display = || display_in(0);
        let chosen = || match self.values[id][0] {
            Value::Macro(chosen) => chosen,
            _ => None,
        };
        let prop = || {
            self.input(
                id,
                0,
                match self.values[id][0] {
                    Value::Prop(chosen) => chosen,
                    _ => None,
                },
            )
        };
        let text_in = |slot: usize| {
            self.input(
                id,
                slot,
                match &self.values[id][slot] {
                    Value::Text(text) | Value::Number(text) => text.clone(),
                    _ => String::new(),
                },
            )
        };
        let rich_in = |slot: usize| match (&self.named[id][slot], &self.values[id][slot]) {
            (Some(name), _) => model::TextValue::Variable {
                variable: name.clone(),
            },
            (None, Value::Rich(text)) => text.clone(),
            (None, Value::Text(text)) => model::TextValue::Text(text.clone()),
            _ => model::TextValue::default(),
        };
        let timer_in = |slot: usize| {
            self.input(
                id,
                slot,
                match &self.values[id][slot] {
                    Value::Timer(timer) => *timer,
                    _ => None,
                },
            )
        };
        let own_timer = || match &self.values[id][0] {
            Value::Timer(timer) => *timer,
            _ => None,
        };
        let screen_in = |slot: usize| {
            self.input(
                id,
                slot,
                match self.values[id][slot] {
                    Value::Screen(screen) => screen,
                    _ => None,
                },
            )
        };
        match self.kinds[id] {
            FORWARD => Block::Forward { slides: count() },
            BACK => Block::Back { slides: count() },
            BLACK_DISPLAY => Block::BlackDisplay { display: display() },
            BLACK => Block::Black,
            CLEAR_DISPLAY => Block::ClearDisplay { display: display() },
            CLEAR => Block::Clear,
            WAIT => Block::Wait {
                tenths: self.input(
                    id,
                    0,
                    match self.values[id][0] {
                        Value::Tenths(tenths) => tenths,
                        _ => 10,
                    },
                ),
            },
            REPEAT => Block::Repeat {
                times: count(),
                body: self.bodies[id]
                    .iter()
                    .map(|inner| self.to_block(*inner))
                    .collect(),
            },
            END_MACRO => Block::EndMacro,
            START_MACRO => Block::StartMacro { macro_id: chosen() },
            START_MACRO_AND_WAIT => Block::StartMacroAndWait { macro_id: chosen() },
            SHOW_PROP_ON => Block::ShowPropOn {
                prop: prop(),
                display: display_in(1),
            },
            SHOW_PROP => Block::ShowProp { prop: prop() },
            HIDE_PROP_FROM => Block::HidePropFrom {
                prop: prop(),
                display: display_in(1),
            },
            HIDE_PROP => Block::HideProp { prop: prop() },
            HIDE_ALL_PROPS => Block::HideAllProps,
            FORWARD_DECKS => Block::ForwardDecks { decks: count() },
            BACK_DECKS => Block::BackDecks { decks: count() },
            SET_SCREEN => Block::SetScreen {
                display: display(),
                screen: screen_in(1),
            },
            SET_CLASS_TEXT => Block::SetClassText {
                class: text_in(0),
                text: rich_in(1),
            },
            TIMER => Block::Timer { timer: own_timer() },
            JOIN => Block::Join {
                left: rich_in(0),
                right: rich_in(1),
            },
            START_TIMER => Block::StartTimer { timer: timer_in(0) },
            STOP_TIMER => Block::StopTimer { timer: timer_in(0) },
            RESET_TIMER => Block::ResetTimer { timer: timer_in(0) },
            ADD_TIME => Block::AddTime {
                time: text_in(0),
                timer: timer_in(1),
            },
            WHEN_TIMER_ENDS => Block::WhenTimerEnds { timer: own_timer() },
            TIMER_DONE | TIMER_RUNNING => Block::TimerCheck(model::TimerCondition {
                timer: timer_in(0),
                running: self.kinds[id] == TIMER_RUNNING,
            }),
            HIDE_CLASS => Block::HideClass { class: text_in(0) },
            SHOW_CLASS => Block::ShowClass { class: text_in(0) },
            VARIABLE_DISPLAY | VARIABLE_PROP | VARIABLE_SCREEN => Block::Variable(
                variable_of(&self.values[id][0]).unwrap_or(model::Variable::Display(String::new())),
            ),
            IS | IS_NOT => {
                let side = |slot: usize| match &self.values[id][slot] {
                    Value::Side(side) => side.clone(),
                    _ => None,
                };
                Block::Compare(model::Condition {
                    left: side(0),
                    right: side(1),
                    negated: self.kinds[id] == IS_NOT,
                    timer: None,
                })
            }
            IF | IF_ELSE => {
                let condition = match &self.values[id][0] {
                    Value::Condition(condition) => condition.clone(),
                    _ => None,
                };
                let blocks =
                    |list: &[usize]| list.iter().map(|inner| self.to_block(*inner)).collect();
                if self.kinds[id] == IF {
                    Block::If {
                        condition,
                        body: blocks(&self.bodies[id]),
                    }
                } else {
                    Block::IfElse {
                        condition,
                        body: blocks(&self.bodies[id]),
                        else_body: blocks(&self.else_bodies[id]),
                    }
                }
            }
            SET_OUTPUT_VOLUME | SET_MONITOR_VOLUME | SET_SLIDE_VOLUME => {
                let percent = self.input(
                    id,
                    0,
                    match self.values[id][0] {
                        Value::Percent(percent) => percent,
                        _ => 100,
                    },
                );
                match self.kinds[id] {
                    SET_OUTPUT_VOLUME => Block::SetOutputVolume { percent },
                    SET_MONITOR_VOLUME => Block::SetMonitorVolume { percent },
                    _ => Block::SetSlideVolume { percent },
                }
            }
            WHEN_CHANGES => Block::WhenVariableChanges {
                variable: self.named[id][0].clone(),
            },
            kind if is_named(kind) => Block::Named {
                name: self.variable_name(id).unwrap_or_default().to_string(),
                kind: variable_kind_of(kind).unwrap_or(model::VariableKind::Text),
            },
            kind if is_set(kind) => {
                let value = match variable_kind_of(kind) {
                    Some(model::VariableKind::Number) => model::VariableValue::Number(text_in(1)),
                    Some(model::VariableKind::Display) => {
                        model::VariableValue::Display(display_in(1))
                    }
                    Some(model::VariableKind::Prop) => model::VariableValue::Prop(self.input(
                        id,
                        1,
                        match self.values[id][1] {
                            Value::Prop(chosen) => chosen,
                            _ => None,
                        },
                    )),
                    Some(model::VariableKind::Screen) => model::VariableValue::Screen(screen_in(1)),
                    Some(model::VariableKind::Timer) => model::VariableValue::Timer(timer_in(1)),
                    _ => model::VariableValue::Text(rich_in(1)),
                };
                Block::SetVariable {
                    name: self.variable_name(id).unwrap_or_default().to_string(),
                    value,
                }
            }
            _ => Block::WhenMacroRuns,
        }
    }
}
