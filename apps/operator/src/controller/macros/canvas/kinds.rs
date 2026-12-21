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

// Timers (ADR-0014): the library's timers, as the Show tab lists them.
pub(crate) const TIMER: i32 = 33;

pub(crate) const START_TIMER: i32 = 34;

pub(crate) const STOP_TIMER: i32 = 35;

pub(crate) const RESET_TIMER: i32 = 36;

pub(crate) const ADD_TIME: i32 = 37;

pub(crate) const WHEN_TIMER_ENDS: i32 = 38;

pub(crate) const TIMER_DONE: i32 = 39;

pub(crate) const TIMER_RUNNING: i32 = 40;

pub(crate) const JOIN: i32 = 41;

// Variables of the macro (ADR-0014): a "set" block for each kind of
// variable, in the order of `model::VariableKind::ALL`, then "When it
// changes", then a round block for each kind.
pub(crate) const SET_TEXT: i32 = 42;

pub(crate) const SET_TIMER: i32 = 47;

pub(crate) const WHEN_CHANGES: i32 = 48;

pub(crate) const TEXT_OVAL: i32 = 49;

pub(crate) const TIMER_OVAL: i32 = 54;

/// The last kind of block: kinds run from 0 to this.
pub(crate) const LAST_KIND: i32 = TIMER_OVAL;

/// "set" blocks, one kind for each kind of variable.
pub(crate) fn is_set(kind: i32) -> bool {
    (SET_TEXT..=SET_TIMER).contains(&kind)
}

/// A macro variable's round block (a copy out of a "set" block).
pub(crate) fn is_named(kind: i32) -> bool {
    (TEXT_OVAL..=TIMER_OVAL).contains(&kind)
}

/// The kind of variable a "set" block or round block of `kind` is for.
pub(crate) fn variable_kind_of(kind: i32) -> Option<model::VariableKind> {
    let index = if is_set(kind) {
        kind - SET_TEXT
    } else if is_named(kind) {
        kind - TEXT_OVAL
    } else {
        return None;
    };
    model::VariableKind::ALL.get(index as usize).copied()
}

/// Where `kind` is in `model::VariableKind::ALL`.
fn place_of(kind: model::VariableKind) -> i32 {
    model::VariableKind::ALL
        .iter()
        .position(|each| *each == kind)
        .map_or(0, |index| index as i32)
}

/// The "set" block for variables of `kind`.
pub(crate) fn set_kind(kind: model::VariableKind) -> i32 {
    SET_TEXT + place_of(kind)
}

/// The round block for variables of `kind`.
pub(crate) fn named_kind(kind: model::VariableKind) -> i32 {
    TEXT_OVAL + place_of(kind)
}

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
    is_variable(kind) || kind == TIMER || kind == JOIN || is_named(kind)
}

/// Pointed blocks that go into an "if": "is" and the timer checks.
pub(crate) fn is_check(kind: i32) -> bool {
    is_compare(kind) || kind == TIMER_DONE || kind == TIMER_RUNNING
}

/// Blocks that are never in a stack: what goes into places.
pub(crate) fn stands_alone(kind: i32) -> bool {
    is_reporter(kind) || is_check(kind)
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
    kind == WHEN_MACRO_RUNS || kind == WHEN_TIMER_ENDS || kind == WHEN_CHANGES
}
