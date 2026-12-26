//! What a running macro asks for.

use std::time::Duration;

/// Something a running macro does.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)] // Each variant's doc names its fields.
pub enum Action {
    /// Moves the live slide on this many times (as the → key).
    Forward(u32),
    /// Moves the live slide back this many times (as the ← key).
    Back(u32),
    /// Blacks out one display (by label), or every display with `None`.
    Black(Option<String>),
    /// Brings one display (or every display) back from black.
    Clear(Option<String>),
    /// Waits this long before the next action.
    Wait(Duration),
    /// Stops this run of the macro, every stack of it (ADR-0014).
    End,
    /// Starts another macro (`None`: none chosen), and with `wait` waits
    /// for it to finish.
    StartMacro { macro_id: Option<i64>, wait: bool },
    /// Lays a prop (`None`: none chosen) over one display (by label) or
    /// every display.
    ShowProp {
        prop: Option<i64>,
        display: Option<String>,
    },
    /// Takes a prop off one display or every display.
    HideProp {
        prop: Option<i64>,
        display: Option<String>,
    },
    /// Takes every prop off every display.
    HideAllProps,
    /// Moves this many decks on (positive) or back (negative) in the
    /// playlist (ADR-0014).
    Decks(i64),
    /// Gives a display (by label; empty: none chosen) a screen (`None`:
    /// none chosen).
    SetScreen {
        display: String,
        screen: Option<model::ScreenChoice>,
    },
    /// Screens' text boxes of a class show this: text, a timer's time
    /// (kept up to date), or both (ADR-0014).
    ClassText {
        class: String,
        text: model::TextValue,
    },
    /// Does something to one of the library's timers (by id, ADR-0014).
    Timer { timer: i64, does: TimerDoes },
    /// Hides (or shows) screens' elements of a class.
    ClassHidden { class: String, hidden: bool },
    /// Sets a volume, in percent (ADR-0014).
    Volume { which: VolumeOf, percent: u32 },
    /// A "set" block gave this variable a different value (ADR-0014): its
    /// "When it changes" stacks start.
    Changed(String),
}

/// What a timer block does to its timer (ADR-0014), as the Timers list's
/// buttons do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerDoes {
    /// Counts down, from where it stopped.
    Start,
    /// Holds it where it is.
    Stop,
    /// Back to its full time, not counting.
    Reset,
    /// Adds a length as typed ("5:00"; "-1:00" takes a minute off).
    Add(String),
}

/// Which volume a volume block sets (ADR-0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeOf {
    /// Audio Output's (kept, as the Settings slider).
    Output,
    /// Audio Monitoring's (kept).
    Monitor,
    /// The live slide's, until another slide goes live.
    Slide,
}
