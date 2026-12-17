//! Laying a saved macro out as blocks.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    ADD_TIME, BACK, BACK_DECKS, BLACK, BLACK_DISPLAY, CLEAR, CLEAR_DISPLAY, COUNT_FOR,
    COUNT_FOR_KEEP, COUNT_UNTIL, COUNT_UNTIL_KEEP, CREATE_TIMER, END_MACRO, FORWARD, FORWARD_DECKS,
    HIDE_ALL_PROPS, HIDE_CLASS, HIDE_PROP, HIDE_PROP_FROM, IF, IF_ELSE, IS, IS_NOT, JOIN,
    PAUSE_TIMER, REPEAT, RESUME_TIMER, SET_CLASS_TEXT, SET_MONITOR_VOLUME, SET_OUTPUT_VOLUME,
    SET_SCREEN, SET_SLIDE_VOLUME, SHOW_CLASS, SHOW_PROP, SHOW_PROP_ON, START_MACRO,
    START_MACRO_AND_WAIT, STOP_TIMER, TIMER, TIMER_DONE, TIMER_RUNNING, WAIT, WHEN_MACRO_RUNS,
    WHEN_TIMER_ENDS, variable_kind,
};
use crate::controller::macros::canvas::lists::Stack;
use crate::controller::macros::canvas::values::{Value, default_value, variable_value};
use model::Block;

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
        self.bodies.push(Vec::new());
        self.else_bodies.push(Vec::new());
        self.deleted.push(false);
        self.kinds.len() - 1
    }

    /// Adds `block` (and its body) as new blocks. Returns its id.
    pub(crate) fn add_block(&mut self, block: &Block) -> usize {
        let one = |value: Value| [value, Value::None];
        let (kind, values) = match block {
            Block::WhenMacroRuns => (WHEN_MACRO_RUNS, one(Value::None)),
            Block::Forward { slides } => (FORWARD, one(Value::Count(*slides))),
            Block::Back { slides } => (BACK, one(Value::Count(*slides))),
            Block::BlackDisplay { display } => {
                (BLACK_DISPLAY, one(Value::Display(display.clone())))
            }
            Block::Black => (BLACK, one(Value::None)),
            Block::ClearDisplay { display } => {
                (CLEAR_DISPLAY, one(Value::Display(display.clone())))
            }
            Block::Clear => (CLEAR, one(Value::None)),
            Block::Wait { tenths } => (WAIT, one(Value::Tenths(*tenths))),
            Block::Repeat { times, .. } => (REPEAT, one(Value::Count(*times))),
            Block::EndMacro => (END_MACRO, one(Value::None)),
            Block::StartMacro { macro_id } => (START_MACRO, one(Value::Macro(*macro_id))),
            Block::StartMacroAndWait { macro_id } => {
                (START_MACRO_AND_WAIT, one(Value::Macro(*macro_id)))
            }
            Block::ShowPropOn { prop, display } => (
                SHOW_PROP_ON,
                [Value::Prop(*prop), Value::Display(display.clone())],
            ),
            Block::ShowProp { prop } => (SHOW_PROP, one(Value::Prop(*prop))),
            Block::HidePropFrom { prop, display } => (
                HIDE_PROP_FROM,
                [Value::Prop(*prop), Value::Display(display.clone())],
            ),
            Block::HideProp { prop } => (HIDE_PROP, one(Value::Prop(*prop))),
            Block::HideAllProps => (HIDE_ALL_PROPS, one(Value::None)),
            Block::ForwardDecks { decks } => (FORWARD_DECKS, one(Value::Count(*decks))),
            Block::BackDecks { decks } => (BACK_DECKS, one(Value::Count(*decks))),
            Block::SetScreen { display, screen } => (
                SET_SCREEN,
                [Value::Display(display.clone()), Value::Screen(*screen)],
            ),
            Block::SetClassText { class, text } => (
                SET_CLASS_TEXT,
                [Value::Text(class.clone()), Value::Rich(text.clone())],
            ),
            Block::CreateTimer { name } => (
                CREATE_TIMER,
                [Value::Text(name.clone()), Value::TimerSource],
            ),
            Block::TimerName { name } => (TIMER, one(Value::Text(name.clone()))),
            Block::Join { left, right } => (
                JOIN,
                [Value::Rich(left.clone()), Value::Rich(right.clone())],
            ),
            Block::CountDown {
                timer,
                time,
                until,
                keep_going,
            } => (
                match (until, keep_going) {
                    (false, false) => COUNT_FOR,
                    (false, true) => COUNT_FOR_KEEP,
                    (true, false) => COUNT_UNTIL,
                    (true, true) => COUNT_UNTIL_KEEP,
                },
                [Value::Timer(timer.clone()), Value::Text(time.clone())],
            ),
            Block::StopTimer { timer } => (STOP_TIMER, one(Value::Timer(timer.clone()))),
            Block::PauseTimer { timer } => (PAUSE_TIMER, one(Value::Timer(timer.clone()))),
            Block::ResumeTimer { timer } => (RESUME_TIMER, one(Value::Timer(timer.clone()))),
            Block::AddTime { time, timer } => (
                ADD_TIME,
                [Value::Text(time.clone()), Value::Timer(timer.clone())],
            ),
            Block::WhenTimerEnds { timer } => (WHEN_TIMER_ENDS, one(Value::Timer(timer.clone()))),
            Block::TimerCheck(check) => (
                if check.running {
                    TIMER_RUNNING
                } else {
                    TIMER_DONE
                },
                one(Value::Timer(check.timer.clone())),
            ),
            Block::HideClass { class } => (HIDE_CLASS, one(Value::Text(class.clone()))),
            Block::ShowClass { class } => (SHOW_CLASS, one(Value::Text(class.clone()))),
            Block::Variable(variable) => (variable_kind(variable), one(variable_value(variable))),
            Block::Compare(condition) => (
                if condition.negated { IS_NOT } else { IS },
                [
                    Value::Side(condition.left.clone()),
                    Value::Side(condition.right.clone()),
                ],
            ),
            Block::If { condition, .. } => (IF, one(Value::Condition(condition.clone()))),
            Block::IfElse { condition, .. } => (IF_ELSE, one(Value::Condition(condition.clone()))),
            Block::SetOutputVolume { percent } => {
                (SET_OUTPUT_VOLUME, one(Value::Percent(*percent)))
            }
            Block::SetMonitorVolume { percent } => {
                (SET_MONITOR_VOLUME, one(Value::Percent(*percent)))
            }
            Block::SetSlideVolume { percent } => (SET_SLIDE_VOLUME, one(Value::Percent(*percent))),
        };
        let id = self.add(kind);
        self.values[id] = values;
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
