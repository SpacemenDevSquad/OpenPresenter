//! What a macro does.

use crate::macros::variables::{Input, Side, VariableKind, VariableValue};
use serde::{Deserialize, Serialize};

/// A column of blocks on the Macros canvas: each block's top sits on the
/// one above. `x` and `y` are its top-left corner, in canvas units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockStack {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Its blocks, top to bottom.
    pub blocks: Vec<Block>,
}

/// A macro block (ADR-0014): what a macro does, step by step.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Block {
    /// "When this macro runs": starts a macro (a hat block, always on
    /// top). Each stack under one runs when the macro runs.
    WhenMacroRuns,
    /// "forward X slides": moves the live slide on `slides` times, as the
    /// → key does.
    Forward {
        /// How many slides (at least 1).
        slides: Input<u32>,
    },
    /// "back X slides": moves the live slide back `slides` times.
    Back {
        /// How many slides (at least 1).
        slides: Input<u32>,
    },
    /// "black screen on display X": blacks out one display.
    BlackDisplay {
        /// The display's label (as Settings → Displays lists it); empty
        /// until one is chosen.
        display: Input<String>,
    },
    /// "black screen": blacks out every display.
    Black,
    /// "clear screen on display X": brings one display back from black.
    ClearDisplay {
        /// The display's label; empty until one is chosen.
        display: Input<String>,
    },
    /// "clear screen": brings every display back from black.
    Clear,
    /// "Wait X seconds": waits before the next block.
    Wait {
        /// How long, in tenths of a second (1 to 36000).
        tenths: Input<u32>,
    },
    /// "repeat X times": runs the blocks inside it `times` times, then
    /// carries on.
    Repeat {
        /// How many times (at least 1).
        times: Input<u32>,
        /// The blocks inside, top to bottom.
        body: Vec<Block>,
    },
    /// "end macro" (ADR-0014): stops this run of the macro at once, every
    /// one of its stacks.
    EndMacro,
    /// "start macro X": starts another macro (by its id in the library),
    /// which runs on its own; this one carries on at once.
    StartMacro {
        /// Which macro; `None` until one is chosen.
        macro_id: Option<i64>,
    },
    /// "start macro X and wait for finish": starts another macro and
    /// carries on when it is done.
    StartMacroAndWait {
        /// Which macro; `None` until one is chosen.
        macro_id: Option<i64>,
    },
    /// "overlay prop X on display X": lays a prop over one display.
    ShowPropOn {
        /// Which prop (its id in the library); `None` until chosen.
        prop: Input<Option<i64>>,
        /// The display's label; empty until chosen.
        display: Input<String>,
    },
    /// "overlay prop X": lays a prop over every display.
    ShowProp {
        /// Which prop; `None` until chosen.
        prop: Input<Option<i64>>,
    },
    /// "remove prop X from display X": takes a prop off one display.
    HidePropFrom {
        /// Which prop; `None` until chosen.
        prop: Input<Option<i64>>,
        /// The display's label; empty until chosen.
        display: Input<String>,
    },
    /// "remove prop X": takes a prop off every display.
    HideProp {
        /// Which prop; `None` until chosen.
        prop: Input<Option<i64>>,
    },
    /// "remove all props": takes every prop off every display.
    HideAllProps,
    /// "forward X decks" (ADR-0014): goes to the first slide of the deck
    /// `decks` decks on from the live one in the playlist.
    ForwardDecks {
        /// How many decks (at least 1).
        decks: Input<u32>,
    },
    /// "back X decks": goes to the first slide of the deck `decks` decks
    /// before the live one.
    BackDecks {
        /// How many decks (at least 1).
        decks: Input<u32>,
    },
    /// "set display X to screen X": gives a display a screen, as Settings →
    /// Displays does (remembered).
    SetScreen {
        /// The display's label; empty until chosen.
        display: Input<String>,
        /// The screen; `None` until chosen.
        screen: Input<Option<ScreenChoice>>,
    },
    /// "set class X text boxes to Y": screens' text boxes of class `class`
    /// show `text` (until the output engine restarts).
    SetClassText {
        /// The class name.
        class: Input<String>,
        /// What they show: text, a timer, or both joined (ADR-0014).
        text: TextValue,
    },
    /// "hide class X elements": hides screens' elements of class `class`
    /// (until the output engine restarts).
    HideClass {
        /// The class name.
        class: Input<String>,
    },
    /// "show class X elements": shows them again.
    ShowClass {
        /// The class name.
        class: Input<String>,
    },
    /// A variable on its own on the canvas (ADR-0014): a display, prop or
    /// screen, waiting to be dropped into a block. It doesn't run.
    Variable(Variable),
    /// "X is Y" (or "is not") on its own on the canvas, waiting to be
    /// dropped into an "if". It doesn't run.
    Compare(Condition),
    /// "if (condition) then": runs the blocks inside it when the condition
    /// holds (an empty condition doesn't).
    If {
        /// The condition; `None` until one is dropped in.
        condition: Option<Condition>,
        /// The blocks inside, top to bottom.
        body: Vec<Block>,
    },
    /// "if (condition) then … else …": runs one stack of blocks or the
    /// other.
    IfElse {
        /// The condition; `None` until one is dropped in.
        condition: Option<Condition>,
        /// The blocks run when it holds.
        body: Vec<Block>,
        /// The blocks run when it doesn't.
        else_body: Vec<Block>,
    },
    /// "set audio output volume to X %" (ADR-0014): Settings → Audio →
    /// Audio Output's volume, kept.
    SetOutputVolume {
        /// From 0 to 100 (normal).
        percent: Input<u32>,
    },
    /// "set monitoring volume to X %": Audio Monitoring's volume, kept.
    SetMonitorVolume {
        /// From 0 to 100 (normal).
        percent: Input<u32>,
    },
    /// "set this slide's volume to X %": the live slide's sound (videos,
    /// sounds, live sound inputs) until another slide goes live.
    SetSlideVolume {
        /// From 0 to 100 (normal).
        percent: Input<u32>,
    },
    /// A timer of the library (round, ADR-0014): one of the Show tab's
    /// Timers, chosen from a menu, before it is dropped into a block.
    Timer {
        /// The timer's id in the library; `None` until one is chosen.
        timer: Option<i64>,
    },
    /// "join A B" (round): two texts (or timers) one after the other,
    /// before it is dropped into a block.
    Join {
        /// The first part.
        left: TextValue,
        /// The second part.
        right: TextValue,
    },
    /// "start timer T": counts it down, from where it stopped, as Start in
    /// the Timers list does.
    StartTimer {
        /// The timer's id; `None` until one is chosen.
        timer: Input<Option<i64>>,
    },
    /// "stop timer T": holds it where it is.
    StopTimer {
        /// The timer's id.
        timer: Input<Option<i64>>,
    },
    /// "reset timer T": back to its full time, not counting.
    ResetTimer {
        /// The timer's id.
        timer: Input<Option<i64>>,
    },
    /// "add LENGTH to timer T" (a negative length takes time off).
    AddTime {
        /// As typed: "5:00", "-1:00", or minutes.
        time: Input<String>,
        /// The timer's id.
        timer: Input<Option<i64>>,
    },
    /// "When timer T ends" (a hat block): starts the stack under it when
    /// the timer reaches zero, however it was started.
    WhenTimerEnds {
        /// The timer's id.
        timer: Option<i64>,
    },
    /// "timer T is done" or "timer T is running" (pointed), before it is
    /// dropped into an "if".
    TimerCheck(TimerCondition),
    /// "set (name) to X" (ADR-0014): gives one of the macro's variables a
    /// value, of the kind chosen in the block. Every "set" block with the
    /// same name sets the same variable.
    SetVariable {
        /// The variable's name.
        name: String,
        /// The value, which also says the variable's kind.
        value: VariableValue,
    },
    /// A macro variable's round block on its own (a copy dragged out of a
    /// "set" block), before it is dropped into a place. It doesn't run.
    Named {
        /// The variable's name.
        name: String,
        /// Its kind, which says which places it fits.
        kind: VariableKind,
    },
    /// "When (variable) changes" (a hat block): in a run of the macro,
    /// starts the stack under it when a "set" block gives the variable a
    /// different value.
    WhenVariableChanges {
        /// The variable's name; `None` until one is dropped in.
        variable: Option<String>,
    },
}

/// What a text place of a macro block holds (ADR-0014): typed text, a
/// timer (its time, as it counts), a macro variable, or two of these
/// joined.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextValue {
    /// Typed text.
    Text(String),
    /// Two parts, one after the other.
    Join {
        /// The two parts.
        join: Box<(TextValue, TextValue)>,
    },
    /// A timer of the library: its time as it counts.
    Timer {
        /// The timer's id; `None` until one is chosen.
        timer: Option<i64>,
    },
    /// A macro variable: its value when the block runs.
    Variable {
        /// The variable's name.
        variable: String,
    },
}

impl From<&str> for TextValue {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl Default for TextValue {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

/// "timer T is done" or "timer T is running" (ADR-0014).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimerCondition {
    /// The timer's id in the library; `None` until one is chosen.
    pub timer: Input<Option<i64>>,
    /// "is running" (counting); otherwise "is done" (it reached zero
    /// since it was last started or reset).
    pub running: bool,
}

/// A variable (ADR-0014): a display, prop or screen, chosen from a menu.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Variable {
    /// A display, by label (empty: none chosen).
    Display(String),
    /// A prop, by id (`None`: none chosen).
    Prop(Option<i64>),
    /// A screen (`None`: none chosen).
    Screen(Option<ScreenChoice>),
}

/// "X is Y" or "X is not Y" (ADR-0014): what it means depends on what X
/// and Y are (a prop on a display: "is currently overlaying"; a display
/// and a screen: "is set to"; two of a kind: the same one).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Condition {
    /// The left side; `None` until something is dropped or typed in.
    pub left: Option<Side>,
    /// The right side.
    pub right: Option<Side>,
    /// "is not".
    pub negated: bool,
    /// A timer check in place of "is" (ADR-0014): then the sides are
    /// unused.
    pub timer: Option<TimerCondition>,
}

/// A screen a display can be given (ADR-0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScreenChoice {
    /// The default look (no screen).
    Default,
    /// A screen, by its id in the library.
    Screen(i64),
}

#[cfg(test)]
#[path = "../../tests/unit/macros/blocks.rs"]
mod tests;
