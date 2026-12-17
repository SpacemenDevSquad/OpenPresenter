//! The kinds of blocks, by number, and what each can do.

/// The window's number for each block (and its palette position).
pub(crate) const WHEN_MACRO_RUNS: i32 = 0;

pub(crate) const FORWARD: i32 = 1;

pub(crate) const BACK: i32 = 2;

pub(crate) const BLACK_DISPLAY: i32 = 3;

pub(crate) const BLACK: i32 = 4;

pub(crate) const CLEAR_DISPLAY: i32 = 5;

pub(crate) const CLEAR: i32 = 6;

pub(crate) const WAIT: i32 = 7;

pub(crate) const REPEAT: i32 = 8;

pub(crate) const END_MACRO: i32 = 9;

pub(crate) const START_MACRO: i32 = 10;

pub(crate) const START_MACRO_AND_WAIT: i32 = 11;

pub(crate) const SHOW_PROP_ON: i32 = 12;

pub(crate) const SHOW_PROP: i32 = 13;

pub(crate) const HIDE_PROP_FROM: i32 = 14;

pub(crate) const HIDE_PROP: i32 = 15;

pub(crate) const HIDE_ALL_PROPS: i32 = 16;

pub(crate) const FORWARD_DECKS: i32 = 17;

pub(crate) const BACK_DECKS: i32 = 18;

pub(crate) const SET_SCREEN: i32 = 19;

pub(crate) const SET_CLASS_TEXT: i32 = 20;

pub(crate) const HIDE_CLASS: i32 = 21;

pub(crate) const SHOW_CLASS: i32 = 22;

pub(crate) const VARIABLE_DISPLAY: i32 = 23;

pub(crate) const VARIABLE_PROP: i32 = 24;

pub(crate) const VARIABLE_SCREEN: i32 = 25;

pub(crate) const IS: i32 = 26;

pub(crate) const IS_NOT: i32 = 27;

pub(crate) const IF: i32 = 28;

pub(crate) const IF_ELSE: i32 = 29;

pub(crate) const SET_OUTPUT_VOLUME: i32 = 30;

pub(crate) const SET_MONITOR_VOLUME: i32 = 31;

pub(crate) const SET_SLIDE_VOLUME: i32 = 32;

// Timers (ADR-0014).
pub(crate) const CREATE_TIMER: i32 = 33;

pub(crate) const TIMER: i32 = 34;

pub(crate) const COUNT_FOR: i32 = 35;

pub(crate) const COUNT_FOR_KEEP: i32 = 36;

pub(crate) const COUNT_UNTIL: i32 = 37;

pub(crate) const COUNT_UNTIL_KEEP: i32 = 38;

pub(crate) const STOP_TIMER: i32 = 39;

pub(crate) const PAUSE_TIMER: i32 = 40;

pub(crate) const RESUME_TIMER: i32 = 41;

pub(crate) const ADD_TIME: i32 = 42;

pub(crate) const WHEN_TIMER_ENDS: i32 = 43;

pub(crate) const TIMER_DONE: i32 = 44;

pub(crate) const TIMER_RUNNING: i32 = 45;

pub(crate) const JOIN: i32 = 46;

/// Variables (ADR-0014): round blocks that go into other blocks.
pub(crate) fn is_variable(kind: i32) -> bool {
    (VARIABLE_DISPLAY..=VARIABLE_SCREEN).contains(&kind)
}

/// "is" and "is not": pointed blocks that go into an "if".
fn is_compare(kind: i32) -> bool {
    kind == IS || kind == IS_NOT
}

/// Round blocks that go into other blocks' places: variables, timers and
/// "join" (ADR-0014).
pub(crate) fn is_reporter(kind: i32) -> bool {
    is_variable(kind) || kind == TIMER || kind == JOIN
}

/// Pointed blocks that go into an "if": "is" and the timer checks.
pub(crate) fn is_check(kind: i32) -> bool {
    is_compare(kind) || kind == TIMER_DONE || kind == TIMER_RUNNING
}

/// Blocks that are never in a stack: what goes into places, and "create
/// timer" (it only names a timer).
pub(crate) fn stands_alone(kind: i32) -> bool {
    is_reporter(kind) || is_check(kind) || kind == CREATE_TIMER
}

/// Blocks shaped like a C, with a stack of blocks inside.
pub(crate) fn holds_blocks(kind: i32) -> bool {
    matches!(kind, REPEAT | IF | IF_ELSE)
}

/// The kind of variable block `variable` is.
pub(crate) fn variable_kind(variable: &model::Variable) -> i32 {
    match variable {
        model::Variable::Display(_) => VARIABLE_DISPLAY,
        model::Variable::Prop(_) => VARIABLE_PROP,
        model::Variable::Screen(_) => VARIABLE_SCREEN,
    }
}

pub(crate) fn is_hat(kind: i32) -> bool {
    kind == WHEN_MACRO_RUNS || kind == WHEN_TIMER_ENDS || kind == CREATE_TIMER
}
