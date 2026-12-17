//! Turning the blocks back into a macro.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::{
    ADD_TIME, BACK, BACK_DECKS, BLACK, BLACK_DISPLAY, CLEAR, CLEAR_DISPLAY, COUNT_FOR,
    COUNT_FOR_KEEP, COUNT_UNTIL, COUNT_UNTIL_KEEP, CREATE_TIMER, END_MACRO, FORWARD, FORWARD_DECKS,
    HIDE_ALL_PROPS, HIDE_CLASS, HIDE_PROP, HIDE_PROP_FROM, IF, IF_ELSE, IS, IS_NOT, JOIN,
    PAUSE_TIMER, REPEAT, RESUME_TIMER, SET_CLASS_TEXT, SET_MONITOR_VOLUME, SET_OUTPUT_VOLUME,
    SET_SCREEN, SET_SLIDE_VOLUME, SHOW_CLASS, SHOW_PROP, SHOW_PROP_ON, START_MACRO,
    START_MACRO_AND_WAIT, STOP_TIMER, TIMER, TIMER_DONE, TIMER_RUNNING, VARIABLE_DISPLAY,
    VARIABLE_PROP, VARIABLE_SCREEN, WAIT, WHEN_TIMER_ENDS,
};
use crate::controller::macros::canvas::values::{Value, variable_of};
use model::Block;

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

    /// Block `id` (and its body) as a macro keeps it.
    pub(crate) fn to_block(&self, id: usize) -> Block {
        let count = || match self.values[id][0] {
            Value::Count(count) => count,
            _ => 1,
        };
        let display_in = |slot: usize| match &self.values[id][slot] {
            Value::Display(display) => display.clone(),
            _ => String::new(),
        };
        let display = || display_in(0);
        let chosen = || match self.values[id][0] {
            Value::Macro(chosen) | Value::Prop(chosen) => chosen,
            _ => None,
        };
        let text_in = |slot: usize| match &self.values[id][slot] {
            Value::Text(text) => text.clone(),
            _ => String::new(),
        };
        let rich_in = |slot: usize| match &self.values[id][slot] {
            Value::Rich(text) => text.clone(),
            Value::Text(text) => model::TextValue::Text(text.clone()),
            _ => model::TextValue::default(),
        };
        let timer_in = |slot: usize| match &self.values[id][slot] {
            Value::Timer(timer) => timer.clone(),
            _ => None,
        };
        match self.kinds[id] {
            FORWARD => Block::Forward { slides: count() },
            BACK => Block::Back { slides: count() },
            BLACK_DISPLAY => Block::BlackDisplay { display: display() },
            BLACK => Block::Black,
            CLEAR_DISPLAY => Block::ClearDisplay { display: display() },
            CLEAR => Block::Clear,
            WAIT => Block::Wait {
                tenths: match self.values[id][0] {
                    Value::Tenths(tenths) => tenths,
                    _ => 10,
                },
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
                prop: chosen(),
                display: display_in(1),
            },
            SHOW_PROP => Block::ShowProp { prop: chosen() },
            HIDE_PROP_FROM => Block::HidePropFrom {
                prop: chosen(),
                display: display_in(1),
            },
            HIDE_PROP => Block::HideProp { prop: chosen() },
            HIDE_ALL_PROPS => Block::HideAllProps,
            FORWARD_DECKS => Block::ForwardDecks { decks: count() },
            BACK_DECKS => Block::BackDecks { decks: count() },
            SET_SCREEN => Block::SetScreen {
                display: display(),
                screen: match self.values[id][1] {
                    Value::Screen(screen) => screen,
                    _ => None,
                },
            },
            SET_CLASS_TEXT => Block::SetClassText {
                class: text_in(0),
                text: rich_in(1),
            },
            CREATE_TIMER => Block::CreateTimer { name: text_in(0) },
            TIMER => Block::TimerName { name: text_in(0) },
            JOIN => Block::Join {
                left: rich_in(0),
                right: rich_in(1),
            },
            COUNT_FOR | COUNT_FOR_KEEP | COUNT_UNTIL | COUNT_UNTIL_KEEP => Block::CountDown {
                timer: timer_in(0),
                time: text_in(1),
                until: matches!(self.kinds[id], COUNT_UNTIL | COUNT_UNTIL_KEEP),
                keep_going: matches!(self.kinds[id], COUNT_FOR_KEEP | COUNT_UNTIL_KEEP),
            },
            STOP_TIMER => Block::StopTimer { timer: timer_in(0) },
            PAUSE_TIMER => Block::PauseTimer { timer: timer_in(0) },
            RESUME_TIMER => Block::ResumeTimer { timer: timer_in(0) },
            ADD_TIME => Block::AddTime {
                time: text_in(0),
                timer: timer_in(1),
            },
            WHEN_TIMER_ENDS => Block::WhenTimerEnds { timer: timer_in(0) },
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
                let percent = match self.values[id][0] {
                    Value::Percent(percent) => percent,
                    _ => 100,
                };
                match self.kinds[id] {
                    SET_OUTPUT_VOLUME => Block::SetOutputVolume { percent },
                    SET_MONITOR_VOLUME => Block::SetMonitorVolume { percent },
                    _ => Block::SetSlideVolume { percent },
                }
            }
            _ => Block::WhenMacroRuns,
        }
    }
}
