//! Laying a saved macro out as blocks.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    ADD_TIME, BACK, BACK_DECKS, BLACK, BLACK_DISPLAY, CLEAR, CLEAR_DISPLAY, END_MACRO, FORWARD,
    FORWARD_DECKS, HIDE_ALL_PROPS, HIDE_CLASS, HIDE_PROP, HIDE_PROP_FROM, IF, IF_ELSE, IS, IS_NOT,
    JOIN, REPEAT, RESET_TIMER, SET_CLASS_TEXT, SET_MONITOR_VOLUME, SET_OUTPUT_VOLUME, SET_SCREEN,
    SET_SLIDE_VOLUME, SHOW_CLASS, SHOW_PROP, SHOW_PROP_ON, START_MACRO, START_MACRO_AND_WAIT,
    START_TIMER, STOP_TIMER, TIMER, TIMER_DONE, TIMER_RUNNING, WAIT, WHEN_CHANGES, WHEN_MACRO_RUNS,
    WHEN_TIMER_ENDS, named_kind, set_kind, variable_kind,
};
use crate::controller::macros::canvas::lists::Stack;
use crate::controller::macros::canvas::values::{Value, default_value, variable_value};
use model::{Block, Input, TextValue};

/// One place of a block being laid out: a macro variable in it goes over
/// it.
struct Putting<'a> {
    named: &'a mut Option<String>,
}

/// Place `slot` of the block being laid out, whose variables are `named`.
fn at(named: &mut [Option<String>; 2], slot: usize) -> Putting<'_> {
    Putting {
        named: &mut named[slot],
    }
}

impl Putting<'_> {
    /// The place's own value, or `blank` under a variable.
    fn or<T: Clone>(self, input: &Input<T>, blank: T) -> T {
        match input {
            Input::Set(value) => value.clone(),
            Input::Variable(name) => {
                *self.named = Some(name.clone());
                blank
            }
        }
    }

    /// A text place: a variable on its own goes over it.
    fn text(self, text: &TextValue) -> TextValue {
        match text {
            TextValue::Variable { variable } => {
                *self.named = Some(variable.clone());
                TextValue::default()
            }
            text => text.clone(),
        }
    }
}

impl Canvas {
    /// A canvas showing `stacks` (a macro's blocks), with the block widths
    /// the window measured (`widths`).
    pub(crate) fn from_stacks(stacks: &[model::BlockStack], widths: Vec<f32>) -> Self {
        let mut canvas = Self {
            widths,
            ..Self::default()
        };
        for stack in stacks {
            let blocks = stack
                .blocks
                .iter()
                .map(|block| canvas.add_block(block))
                .collect();
            canvas.stacks.push(Stack {
                x: stack.x as f32,
                y: stack.y as f32,
                blocks,
            });
        }
        canvas
    }

    /// A new block of `kind` (with its default value), on no stack yet.
    pub(crate) fn add(&mut self, kind: i32) -> usize {
        self.kinds.push(kind);
        self.values.push(default_value(kind));
        self.named.push([None, None]);
        self.bodies.push(Vec::new());
        self.else_bodies.push(Vec::new());
        self.deleted.push(false);
        self.kinds.len() - 1
    }

    /// Adds `block` (and its body) as new blocks. Returns its id.
    pub(crate) fn add_block(&mut self, block: &Block) -> usize {
        // A macro variable in a place (ADR-0014) goes over it; the place
        // keeps the value a new block has there.
        let mut named: [Option<String>; 2] = [None, None];
        let (kind, values) = {
            let one = |value: Value| [value, Value::None];
            match block {
                Block::WhenMacroRuns => (WHEN_MACRO_RUNS, one(Value::None)),
                Block::Forward { slides } => {
                    (FORWARD, one(Value::Count(at(&mut named, 0).or(slides, 1))))
                }
                Block::Back { slides } => {
                    (BACK, one(Value::Count(at(&mut named, 0).or(slides, 1))))
                }
                Block::BlackDisplay { display } => (
                    BLACK_DISPLAY,
                    one(Value::Display(at(&mut named, 0).or(display, String::new()))),
                ),
                Block::Black => (BLACK, one(Value::None)),
                Block::ClearDisplay { display } => (
                    CLEAR_DISPLAY,
                    one(Value::Display(at(&mut named, 0).or(display, String::new()))),
                ),
                Block::Clear => (CLEAR, one(Value::None)),
                Block::Wait { tenths } => {
                    (WAIT, one(Value::Tenths(at(&mut named, 0).or(tenths, 10))))
                }
                Block::Repeat { times, .. } => {
                    (REPEAT, one(Value::Count(at(&mut named, 0).or(times, 3))))
                }
                Block::EndMacro => (END_MACRO, one(Value::None)),
                Block::StartMacro { macro_id } => (START_MACRO, one(Value::Macro(*macro_id))),
                Block::StartMacroAndWait { macro_id } => {
                    (START_MACRO_AND_WAIT, one(Value::Macro(*macro_id)))
                }
                Block::ShowPropOn { prop, display } => (
                    SHOW_PROP_ON,
                    [
                        Value::Prop(at(&mut named, 0).or(prop, None)),
                        Value::Display(at(&mut named, 1).or(display, String::new())),
                    ],
                ),
                Block::ShowProp { prop } => (
                    SHOW_PROP,
                    one(Value::Prop(at(&mut named, 0).or(prop, None))),
                ),
                Block::HidePropFrom { prop, display } => (
                    HIDE_PROP_FROM,
                    [
                        Value::Prop(at(&mut named, 0).or(prop, None)),
                        Value::Display(at(&mut named, 1).or(display, String::new())),
                    ],
                ),
                Block::HideProp { prop } => (
                    HIDE_PROP,
                    one(Value::Prop(at(&mut named, 0).or(prop, None))),
                ),
                Block::HideAllProps => (HIDE_ALL_PROPS, one(Value::None)),
                Block::ForwardDecks { decks } => (
                    FORWARD_DECKS,
                    one(Value::Count(at(&mut named, 0).or(decks, 1))),
                ),
                Block::BackDecks { decks } => (
                    BACK_DECKS,
                    one(Value::Count(at(&mut named, 0).or(decks, 1))),
                ),
                Block::SetScreen { display, screen } => (
                    SET_SCREEN,
                    [
                        Value::Display(at(&mut named, 0).or(display, String::new())),
                        Value::Screen(at(&mut named, 1).or(screen, None)),
                    ],
                ),
                Block::SetClassText { class, text } => (
                    SET_CLASS_TEXT,
                    [
                        Value::Text(at(&mut named, 0).or(class, String::new())),
                        Value::Rich(at(&mut named, 1).text(text)),
                    ],
                ),
                Block::Timer { timer } => (TIMER, one(Value::Timer(*timer))),
                Block::Join { left, right } => (
                    JOIN,
                    [
                        Value::Rich(at(&mut named, 0).text(left)),
                        Value::Rich(at(&mut named, 1).text(right)),
                    ],
                ),
                Block::StartTimer { timer } => (
                    START_TIMER,
                    one(Value::Timer(at(&mut named, 0).or(timer, None))),
                ),
                Block::StopTimer { timer } => (
                    STOP_TIMER,
                    one(Value::Timer(at(&mut named, 0).or(timer, None))),
                ),
                Block::ResetTimer { timer } => (
                    RESET_TIMER,
                    one(Value::Timer(at(&mut named, 0).or(timer, None))),
                ),
                Block::AddTime { time, timer } => (
                    ADD_TIME,
                    [
                        Value::Text(at(&mut named, 0).or(time, "1:00".into())),
                        Value::Timer(at(&mut named, 1).or(timer, None)),
                    ],
                ),
                Block::WhenTimerEnds { timer } => (WHEN_TIMER_ENDS, one(Value::Timer(*timer))),
                Block::TimerCheck(check) => (
                    if check.running {
                        TIMER_RUNNING
                    } else {
                        TIMER_DONE
                    },
                    one(Value::Timer(at(&mut named, 0).or(&check.timer, None))),
                ),
                Block::HideClass { class } => (
                    HIDE_CLASS,
                    one(Value::Text(at(&mut named, 0).or(class, String::new()))),
                ),
                Block::ShowClass { class } => (
                    SHOW_CLASS,
                    one(Value::Text(at(&mut named, 0).or(class, String::new()))),
                ),
                Block::Variable(variable) => {
                    (variable_kind(variable), one(variable_value(variable)))
                }
                Block::Compare(condition) => (
                    if condition.negated { IS_NOT } else { IS },
                    [
                        Value::Side(condition.left.clone()),
                        Value::Side(condition.right.clone()),
                    ],
                ),
                Block::If { condition, .. } => (IF, one(Value::Condition(condition.clone()))),
                Block::IfElse { condition, .. } => {
                    (IF_ELSE, one(Value::Condition(condition.clone())))
                }
                Block::SetOutputVolume { percent } => (
                    SET_OUTPUT_VOLUME,
                    one(Value::Percent(at(&mut named, 0).or(percent, 100))),
                ),
                Block::SetMonitorVolume { percent } => (
                    SET_MONITOR_VOLUME,
                    one(Value::Percent(at(&mut named, 0).or(percent, 100))),
                ),
                Block::SetSlideVolume { percent } => (
                    SET_SLIDE_VOLUME,
                    one(Value::Percent(at(&mut named, 0).or(percent, 100))),
                ),
                Block::SetVariable { name, value } => {
                    let held = match value {
                        model::VariableValue::Text(text) => {
                            Value::Rich(at(&mut named, 1).text(text))
                        }
                        model::VariableValue::Number(number) => {
                            Value::Number(at(&mut named, 1).or(number, "0".into()))
                        }
                        model::VariableValue::Display(display) => {
                            Value::Display(at(&mut named, 1).or(display, String::new()))
                        }
                        model::VariableValue::Prop(prop) => {
                            Value::Prop(at(&mut named, 1).or(prop, None))
                        }
                        model::VariableValue::Screen(screen) => {
                            Value::Screen(at(&mut named, 1).or(screen, None))
                        }
                        model::VariableValue::Timer(timer) => {
                            Value::Timer(at(&mut named, 1).or(timer, None))
                        }
                    };
                    (set_kind(value.kind()), [Value::Name(name.clone()), held])
                }
                Block::Named { name, kind } => (named_kind(*kind), one(Value::Name(name.clone()))),
                Block::WhenVariableChanges { variable } => {
                    *at(&mut named, 0).named = variable.clone();
                    (WHEN_CHANGES, one(Value::Hole))
                }
            }
        };
        let id = self.add(kind);
        self.values[id] = values;
        self.named[id] = named;
        match block {
            Block::Repeat { body, .. } | Block::If { body, .. } => {
                self.bodies[id] = body.iter().map(|inner| self.add_block(inner)).collect();
            }
            Block::IfElse {
                body, else_body, ..
            } => {
                self.bodies[id] = body.iter().map(|inner| self.add_block(inner)).collect();
                self.else_bodies[id] = else_body
                    .iter()
                    .map(|inner| self.add_block(inner))
                    .collect();
            }
            _ => {}
        }
        id
    }
}
