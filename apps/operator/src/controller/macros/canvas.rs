//! The blocks on the Macros canvas (ADR-0064, ADR-0066, ADR-0068), with no
//! UI: stacks of blocks, "repeat" blocks holding stacks of their own, the
//! values typed into blocks, snapping, the selection, and copying.
//!
//! Positions are in canvas units (the grid's, before zooming). A stack is
//! a column of blocks: each block's top sits on the one above. A "repeat"
//! block is shaped like a C: its own stack (its body) sits inside the C,
//! [`INDENT`] in from its left edge, under its top bar. Dragging a block
//! takes it and every block under it in its stack, as in Scratch.

use model::Block;

/// The window's number for each block (and its palette position).
pub(super) const WHEN_MACRO_RUNS: i32 = 0;
pub(super) const FORWARD: i32 = 1;
pub(super) const BACK: i32 = 2;
pub(super) const BLACK_DISPLAY: i32 = 3;
pub(super) const BLACK: i32 = 4;
pub(super) const CLEAR_DISPLAY: i32 = 5;
pub(super) const CLEAR: i32 = 6;
pub(super) const WAIT: i32 = 7;
pub(super) const REPEAT: i32 = 8;
pub(super) const END_MACRO: i32 = 9;
pub(super) const START_MACRO: i32 = 10;
pub(super) const START_MACRO_AND_WAIT: i32 = 11;
pub(super) const SHOW_PROP_ON: i32 = 12;
pub(super) const SHOW_PROP: i32 = 13;
pub(super) const HIDE_PROP_FROM: i32 = 14;
pub(super) const HIDE_PROP: i32 = 15;
pub(super) const HIDE_ALL_PROPS: i32 = 16;
pub(super) const FORWARD_DECKS: i32 = 17;
pub(super) const BACK_DECKS: i32 = 18;
pub(super) const SET_SCREEN: i32 = 19;
pub(super) const SET_CLASS_TEXT: i32 = 20;
pub(super) const HIDE_CLASS: i32 = 21;
pub(super) const SHOW_CLASS: i32 = 22;
pub(super) const VARIABLE_DISPLAY: i32 = 23;
pub(super) const VARIABLE_PROP: i32 = 24;
pub(super) const VARIABLE_SCREEN: i32 = 25;
pub(super) const IS: i32 = 26;
pub(super) const IS_NOT: i32 = 27;
pub(super) const IF: i32 = 28;
pub(super) const IF_ELSE: i32 = 29;
pub(super) const SET_OUTPUT_VOLUME: i32 = 30;
pub(super) const SET_MONITOR_VOLUME: i32 = 31;
pub(super) const SET_SLIDE_VOLUME: i32 = 32;
// Timers (ADR-0082).
pub(super) const CREATE_TIMER: i32 = 33;
pub(super) const TIMER: i32 = 34;
pub(super) const COUNT_FOR: i32 = 35;
pub(super) const COUNT_FOR_KEEP: i32 = 36;
pub(super) const COUNT_UNTIL: i32 = 37;
pub(super) const COUNT_UNTIL_KEEP: i32 = 38;
pub(super) const STOP_TIMER: i32 = 39;
pub(super) const PAUSE_TIMER: i32 = 40;
pub(super) const RESUME_TIMER: i32 = 41;
pub(super) const ADD_TIME: i32 = 42;
pub(super) const WHEN_TIMER_ENDS: i32 = 43;
pub(super) const TIMER_DONE: i32 = 44;
pub(super) const TIMER_RUNNING: i32 = 45;
pub(super) const JOIN: i32 = 46;

/// The height of a variable (round) and an "is" block (pointed ends).
const VALUE_HEIGHT: f32 = 40.0;
/// An "if … else" block's middle bar (with "else").
const ELSE_BAR: f32 = 40.0;

/// Variables (ADR-0071): round blocks that go into other blocks.
fn is_variable(kind: i32) -> bool {
    (VARIABLE_DISPLAY..=VARIABLE_SCREEN).contains(&kind)
}

/// "is" and "is not": pointed blocks that go into an "if".
fn is_compare(kind: i32) -> bool {
    kind == IS || kind == IS_NOT
}

/// Round blocks that go into other blocks' places: variables, timers and
/// "join" (ADR-0082).
fn is_reporter(kind: i32) -> bool {
    is_variable(kind) || kind == TIMER || kind == JOIN
}

/// Pointed blocks that go into an "if": "is" and the timer checks.
fn is_check(kind: i32) -> bool {
    is_compare(kind) || kind == TIMER_DONE || kind == TIMER_RUNNING
}

/// Blocks that are never in a stack: what goes into places, and "create
/// timer" (it only names a timer).
fn stands_alone(kind: i32) -> bool {
    is_reporter(kind) || is_check(kind) || kind == CREATE_TIMER
}

/// Blocks shaped like a C, with a stack of blocks inside.
fn holds_blocks(kind: i32) -> bool {
    matches!(kind, REPEAT | IF | IF_ELSE)
}

/// The kind of variable block `variable` is.
fn variable_kind(variable: &model::Variable) -> i32 {
    match variable {
        model::Variable::Display(_) => VARIABLE_DISPLAY,
        model::Variable::Prop(_) => VARIABLE_PROP,
        model::Variable::Screen(_) => VARIABLE_SCREEN,
    }
}

/// A block's height, without the tab under it.
const BLOCK_HEIGHT: f32 = 48.0;
/// A hat block's height, its dome included.
const HAT_HEIGHT: f32 = 64.0;
/// A "repeat" block's bottom bar, and the room an empty body takes.
const REPEAT_FOOT: f32 = 24.0;
const EMPTY_BODY: f32 = 24.0;
/// How far a "repeat" block's body sits in from its left edge.
pub(super) const INDENT: f32 = 16.0;
/// How close (in canvas units) a dragged stack has to come to snap on.
const SNAP_DISTANCE: f32 = 32.0;
/// About how wide a block is, until the window says (it sizes blocks to
/// their words).
const BLOCK_WIDTH: f32 = 200.0;

fn is_hat(kind: i32) -> bool {
    kind == WHEN_MACRO_RUNS || kind == WHEN_TIMER_ENDS || kind == CREATE_TIMER
}

/// What a block holds in one of its two places besides its words: a
/// count, a time, or a display, macro or prop chosen from a menu.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    None,
    /// Slides or times.
    Count(u32),
    /// Tenths of a second.
    Tenths(u32),
    /// A volume, in percent from 0 to 100 (ADR-0081).
    Percent(u32),
    /// A timer's place: its name, once one is dropped in (ADR-0082).
    Timer(Option<String>),
    /// A text place that also takes a timer or a "join" (ADR-0082).
    Rich(model::TextValue),
    /// "create timer"'s timer, to drag copies out of (named by the
    /// block's first place).
    TimerSource,
    /// A display's label (empty: none chosen).
    Display(String),
    /// A macro's id (ADR-0069).
    Macro(Option<i64>),
    /// A prop's id (ADR-0069).
    Prop(Option<i64>),
    /// A screen, or the default look (ADR-0070).
    Screen(Option<model::ScreenChoice>),
    /// Text typed in: a class name, or what text boxes show (ADR-0070).
    Text(String),
    /// A side of "is": a variable dropped in, if any (ADR-0071).
    Side(Option<model::Variable>),
    /// An "if"'s condition: an "is" block dropped in, if any.
    Condition(Option<model::Condition>),
}

/// What a menu chooses: a macro or a prop (shown by name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Macro,
    Prop,
    Screen,
}

/// What a block of `kind` holds as it comes out of the palette, in its
/// two places.
fn default_value(kind: i32) -> [Value; 2] {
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

/// A column of blocks (block ids), its top-left corner at `x`, `y`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stack {
    pub x: f32,
    pub y: f32,
    pub blocks: Vec<usize>,
}

/// A list of blocks: a stack on the canvas, or the stack inside a block
/// shaped like a C (an "if … else" block has two).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Stack(usize),
    Body(usize),
    Else(usize),
}

/// Where a dragged stack would snap on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Snap {
    /// Into `list` at position `at` (the blocks from there on move down
    /// below the dropped ones): under a block, or at the top of a "repeat"
    /// block's body.
    Insert { list: List, at: usize },
    /// On top of stack `stack`.
    Before { stack: usize },
}

/// Copied blocks: columns of blocks, each at its top-left corner.
pub(super) type CopiedBlocks = Vec<(f32, f32, Vec<Block>)>;

/// Where a block is drawn, and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Place {
    pub kind: i32,
    pub x: f32,
    pub y: f32,
    pub shown: bool,
    pub dragged: bool,
    pub selected: bool,
    /// Its values as the block shows them ("" for none, or nothing
    /// chosen yet).
    pub value: String,
    pub value2: String,
    /// A block shaped like a C: the height of the stack inside it (0 for
    /// others), and of an "if … else" block's second stack.
    pub body_height: f32,
    pub else_height: f32,
    /// What kind of variable fills each place (a variable block's kind;
    /// -1 for none): sides of "is", or a variable dropped in.
    pub value_kind: i32,
    pub value2_kind: i32,
    /// An "if"'s condition: whether one is dropped in, its sides (shown,
    /// and their kinds), and whether it is "is not".
    pub condition: Option<ShownCondition>,
}

/// An "if"'s condition as it shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ShownCondition {
    pub left: String,
    pub left_kind: i32,
    pub right: String,
    pub right_kind: i32,
    pub negated: bool,
    /// A timer check (ADR-0082): -1 none, 0 "is done", 1 "is running";
    /// its timer shows as the left side.
    pub timer_check: i32,
}

/// The blocks on the canvas.
#[derive(Debug, Default)]
pub(super) struct Canvas {
    /// Each block's kind, value and body (for "repeat"), by id. Ids are
    /// never reused: a deleted block keeps its place, so the window's rows
    /// stay put while dragging.
    kinds: Vec<i32>,
    values: Vec<[Value; 2]>,
    bodies: Vec<Vec<usize>>,
    /// An "if … else" block's second stack, by id.
    else_bodies: Vec<Vec<usize>>,
    deleted: Vec<bool>,
    /// Where a dragged variable or "is" block would go in (ADR-0071): a
    /// block and a place in it, as the window reports from the mouse.
    slot_target: Option<(usize, usize)>,
    pub(super) stacks: Vec<Stack>,
    /// The stacks being dragged. The first is the one grabbed: it snaps;
    /// the others (the rest of the selection) keep their places beside it.
    pub(super) dragging: Vec<Stack>,
    /// Where the grabbed block is in the grabbed stack.
    grab_offset: (f32, f32),
    snap: Option<Snap>,
    /// The selected blocks (ids).
    pub(super) selected: Vec<usize>,
    /// Each kind's width, as the window draws it from the palette;
    /// [`BLOCK_WIDTH`] until the window says.
    pub(super) widths: Vec<f32>,
}

impl Canvas {
    /// A canvas showing `stacks` (a macro's blocks), with the block widths
    /// the window measured (`widths`).
    pub(super) fn from_stacks(stacks: &[model::BlockStack], widths: Vec<f32>) -> Self {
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

    /// The blocks as a macro keeps them (not the ones being dragged).
    pub(super) fn to_stacks(&self) -> Vec<model::BlockStack> {
        self.stacks
            .iter()
            .map(|stack| model::BlockStack {
                x: stack.x.round() as i32,
                y: stack.y.round() as i32,
                blocks: stack.blocks.iter().map(|id| self.to_block(*id)).collect(),
            })
            .collect()
    }

    /// A new block of `kind` (with its default value), on no stack yet.
    fn add(&mut self, kind: i32) -> usize {
        self.kinds.push(kind);
        self.values.push(default_value(kind));
        self.bodies.push(Vec::new());
        self.else_bodies.push(Vec::new());
        self.deleted.push(false);
        self.kinds.len() - 1
    }

    /// Adds `block` (and its body) as new blocks. Returns its id.
    fn add_block(&mut self, block: &Block) -> usize {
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

    /// Block `id` (and its body) as a macro keeps it.
    fn to_block(&self, id: usize) -> Block {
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

    /// How wide a block of `kind` is drawn.
    fn width(&self, kind: i32) -> f32 {
        usize::try_from(kind)
            .ok()
            .and_then(|index| self.widths.get(index).copied())
            .filter(|width| *width > 0.0)
            .unwrap_or(BLOCK_WIDTH)
    }

    /// Block `id`'s height (a "repeat" block's with its body).
    fn height(&self, id: usize) -> f32 {
        match self.kinds[id] {
            WHEN_MACRO_RUNS | WHEN_TIMER_ENDS | CREATE_TIMER => HAT_HEIGHT,
            REPEAT | IF => BLOCK_HEIGHT + self.body_height(id) + REPEAT_FOOT,
            IF_ELSE => {
                BLOCK_HEIGHT + self.body_height(id) + ELSE_BAR + self.else_height(id) + REPEAT_FOOT
            }
            kind if is_reporter(kind) || is_check(kind) => VALUE_HEIGHT,
            _ => BLOCK_HEIGHT,
        }
    }

    /// The room the stack inside a block shaped like a C takes.
    fn body_height(&self, id: usize) -> f32 {
        if self.bodies[id].is_empty() {
            EMPTY_BODY
        } else {
            self.stack_height(&self.bodies[id])
        }
    }

    /// The room an "if … else" block's second stack takes.
    fn else_height(&self, id: usize) -> f32 {
        if self.else_bodies[id].is_empty() {
            EMPTY_BODY
        } else {
            self.stack_height(&self.else_bodies[id])
        }
    }

    fn stack_height(&self, blocks: &[usize]) -> f32 {
        blocks.iter().map(|id| self.height(*id)).sum()
    }

    fn list(&self, list: List) -> &Vec<usize> {
        match list {
            List::Stack(index) => &self.stacks[index].blocks,
            List::Body(id) => &self.bodies[id],
            List::Else(id) => &self.else_bodies[id],
        }
    }

    fn list_mut(&mut self, list: List) -> &mut Vec<usize> {
        match list {
            List::Stack(index) => &mut self.stacks[index].blocks,
            List::Body(id) => &mut self.bodies[id],
            List::Else(id) => &mut self.else_bodies[id],
        }
    }

    /// Every list on the canvas (not being dragged): the stacks, then the
    /// bodies of the "repeat" blocks in them, with where each starts.
    fn lists(&self) -> Vec<(List, f32, f32)> {
        let mut lists = Vec::new();
        for (index, stack) in self.stacks.iter().enumerate() {
            lists.push((List::Stack(index), stack.x, stack.y));
            self.body_lists(&stack.blocks, stack.x, stack.y, &mut lists);
        }
        lists
    }

    fn body_lists(&self, blocks: &[usize], x: f32, mut y: f32, lists: &mut Vec<(List, f32, f32)>) {
        for &id in blocks {
            if holds_blocks(self.kinds[id]) {
                let (body_x, body_y) = (x + INDENT, y + BLOCK_HEIGHT);
                lists.push((List::Body(id), body_x, body_y));
                self.body_lists(&self.bodies[id], body_x, body_y, lists);
            }
            if self.kinds[id] == IF_ELSE {
                let else_y = y + BLOCK_HEIGHT + self.body_height(id) + ELSE_BAR;
                lists.push((List::Else(id), x + INDENT, else_y));
                self.body_lists(&self.else_bodies[id], x + INDENT, else_y, lists);
            }
            y += self.height(id);
        }
    }

    /// Where block `id` is: its list and position (not the dragged ones).
    fn find(&self, id: usize) -> Option<(List, usize)> {
        self.lists().into_iter().find_map(|(list, _, _)| {
            self.list(list)
                .iter()
                .position(|block| *block == id)
                .map(|position| (list, position))
        })
    }

    /// Where every block (on the canvas and being dragged) is drawn: its
    /// top-left corner, by id.
    fn corners(&self) -> Vec<Option<(f32, f32, bool)>> {
        let mut corners = vec![None; self.kinds.len()];
        let stacks = self
            .stacks
            .iter()
            .map(|stack| (stack, false))
            .chain(self.dragging.iter().map(|stack| (stack, true)));
        for (stack, dragged) in stacks {
            self.place_column(&stack.blocks, stack.x, stack.y, dragged, &mut corners);
        }
        corners
    }

    fn place_column(
        &self,
        blocks: &[usize],
        x: f32,
        mut y: f32,
        dragged: bool,
        corners: &mut Vec<Option<(f32, f32, bool)>>,
    ) {
        for &id in blocks {
            corners[id] = Some((x, y, dragged));
            if holds_blocks(self.kinds[id]) {
                self.place_column(
                    &self.bodies[id],
                    x + INDENT,
                    y + BLOCK_HEIGHT,
                    dragged,
                    corners,
                );
            }
            if self.kinds[id] == IF_ELSE {
                self.place_column(
                    &self.else_bodies[id],
                    x + INDENT,
                    y + BLOCK_HEIGHT + self.body_height(id) + ELSE_BAR,
                    dragged,
                    corners,
                );
            }
            y += self.height(id);
        }
    }

    /// Where every block is drawn, by id.
    #[cfg(test)]
    pub(super) fn places(&self) -> Vec<Place> {
        self.places_named(&|_, id| id.to_string(), &str::to_string)
    }

    /// Where every block is drawn, by id, with chosen macros and props
    /// shown by name (`name_of`).
    pub(super) fn places_named(
        &self,
        name_of: &dyn Fn(Choice, i64) -> String,
        display_name: &dyn Fn(&str) -> String,
    ) -> Vec<Place> {
        self.corners()
            .into_iter()
            .enumerate()
            .map(|(id, corner)| {
                let (x, y, dragged) = corner.unwrap_or_default();
                Place {
                    kind: self.kinds[id],
                    x,
                    y,
                    shown: corner.is_some() && !self.deleted[id],
                    dragged,
                    selected: self.selected.contains(&id),
                    value: self.value_text(id, 0, name_of, display_name),
                    value2: self.value_text(id, 1, name_of, display_name),
                    body_height: if holds_blocks(self.kinds[id]) {
                        self.body_height(id)
                    } else {
                        0.0
                    },
                    else_height: if self.kinds[id] == IF_ELSE {
                        self.else_height(id)
                    } else {
                        0.0
                    },
                    value_kind: self.side_kind(id, 0),
                    value2_kind: self.side_kind(id, 1),
                    condition: match &self.values[id][0] {
                        Value::Condition(Some(model::Condition {
                            timer: Some(check), ..
                        })) => Some(ShownCondition {
                            left: check.timer.clone().unwrap_or_default(),
                            left_kind: if check.timer.is_some() { TIMER } else { -1 },
                            right: String::new(),
                            right_kind: -1,
                            negated: false,
                            timer_check: i32::from(check.running),
                        }),
                        Value::Condition(Some(condition)) => Some(ShownCondition {
                            left: condition
                                .left
                                .as_ref()
                                .map(|side| variable_text(side, name_of, display_name))
                                .unwrap_or_default(),
                            left_kind: condition.left.as_ref().map_or(-1, variable_kind),
                            right: condition
                                .right
                                .as_ref()
                                .map(|side| variable_text(side, name_of, display_name))
                                .unwrap_or_default(),
                            right_kind: condition.right.as_ref().map_or(-1, variable_kind),
                            negated: condition.negated,
                            timer_check: -1,
                        }),
                        _ => None,
                    },
                }
            })
            .collect()
    }

    /// Block `id`'s value in place `slot` as it shows it: "3", "0.5", a
    /// display's label, a macro's or prop's name, or "" (no value, or
    /// nothing chosen yet).
    fn value_text(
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

    /// The kind of variable in block `id`'s place `slot` (-1 for none).
    fn side_kind(&self, id: usize, slot: usize) -> i32 {
        match &self.values[id][slot] {
            Value::Side(Some(side)) => variable_kind(side),
            // What a timer or text place holds (ADR-0082).
            Value::Timer(Some(_))
            | Value::TimerSource
            | Value::Rich(model::TextValue::Timer { .. }) => TIMER,
            Value::Rich(model::TextValue::Join { .. }) => JOIN,
            _ => -1,
        }
    }

    /// The width of `blocks` drawn as a column (the widest, "repeat"
    /// bodies included).
    fn column_width(&self, blocks: &[usize]) -> f32 {
        blocks
            .iter()
            .map(|id| {
                let own = self.width(self.kinds[*id]);
                if holds_blocks(self.kinds[*id]) {
                    own.max(INDENT + self.column_width(&self.bodies[*id]))
                        .max(INDENT + self.column_width(&self.else_bodies[*id]))
                } else {
                    own
                }
            })
            .fold(0.0, f32::max)
    }

    /// The area the blocks cover (left, top, right, bottom), not counting
    /// the ones being dragged; `None` with no blocks.
    pub(super) fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.stacks
            .iter()
            .filter(|stack| !stack.blocks.is_empty())
            .map(|stack| {
                (
                    stack.x,
                    stack.y,
                    stack.x + self.column_width(&stack.blocks),
                    stack.y + self.stack_height(&stack.blocks),
                )
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    }

    /// A new block of `kind` from the palette, dragged with its top-left
    /// corner at (`x`, `y`), and selected. Returns its id.
    pub(super) fn start_new(&mut self, kind: i32, x: f32, y: f32) -> usize {
        let id = self.add(kind);
        self.dragging = vec![Stack {
            x,
            y,
            blocks: vec![id],
        }];
        self.grab_offset = (0.0, 0.0);
        self.selected = vec![id];
        self.snap = self.find_snap();
        id
    }

    /// Block `id` was pressed: with `add` (⌘ or Shift) it joins the
    /// selection or leaves it; otherwise it is selected, unless it already
    /// is (so a selection can be dragged by any of its blocks).
    pub(super) fn press(&mut self, id: usize, add: bool) {
        if add {
            match self.selected.iter().position(|selected| *selected == id) {
                Some(position) => {
                    self.selected.remove(position);
                }
                None => self.selected.push(id),
            }
        } else if !self.selected.contains(&id) {
            self.selected = vec![id];
        }
    }

    /// Whether block `id` moves with a cut in `cuts` (list, position): it
    /// is in one, or inside a "repeat" block that is.
    fn covered(&self, id: usize, cuts: &[(List, usize)], skip: Option<usize>) -> bool {
        let Some((list, position)) = self.find(id) else {
            return false;
        };
        let cut_here = cuts
            .iter()
            .enumerate()
            .any(|(index, (cut, from))| Some(index) != skip && *cut == list && position >= *from);
        cut_here
            || match list {
                List::Body(owner) | List::Else(owner) => self.covered(owner, cuts, None),
                List::Stack(_) => false,
            }
    }

    /// Starts dragging block `id`, with every block under it; if it is
    /// selected, every selected block (and those under them) comes along.
    pub(super) fn start_drag(&mut self, id: usize) -> bool {
        let Some((home, position)) = self.find(id) else {
            return false;
        };
        if !self.selected.contains(&id) {
            self.selected = vec![id];
        }
        // In each list, its selected blocks from the highest one down (in
        // the grabbed block's list, from it at the latest).
        let mut cuts: Vec<(List, usize)> = Vec::new();
        for (list, _, _) in self.lists() {
            let blocks = self.list(list);
            let first = blocks
                .iter()
                .position(|block| self.selected.contains(block));
            let first = match (first, list == home) {
                (Some(first), true) => Some(first.min(position)),
                (None, true) => Some(position),
                (first, false) => first,
            };
            if let Some(first) = first {
                cuts.push((list, first));
            }
        }
        // A cut inside a "repeat" block that moves anyway goes with it.
        let kept: Vec<(List, usize)> = cuts
            .iter()
            .enumerate()
            .filter(|(index, (list, from))| {
                !self.covered(self.list(*list)[*from], &cuts, Some(*index))
            })
            .map(|(_, cut)| *cut)
            .collect();
        let corners = self.corners();
        // The grabbed block moves with the cut that holds it (or holds the
        // "repeat" block it is in): that cut goes first.
        let grabbed_cut = kept
            .iter()
            .position(|cut| self.covered(id, std::slice::from_ref(cut), None))
            .unwrap_or(0);
        let mut chunks = Vec::new();
        let mut ordered = kept.clone();
        ordered.swap(0, grabbed_cut.min(kept.len().saturating_sub(1)));
        for (list, from) in ordered {
            let head = self.list(list)[from];
            let (x, y, _) = corners[head].unwrap_or_default();
            let blocks = self.list_mut(list).split_off(from);
            chunks.push(Stack { x, y, blocks });
        }
        let Some(first) = chunks.first() else {
            return false;
        };
        let (grab_x, grab_y, _) = corners[id].unwrap_or_default();
        self.grab_offset = (grab_x - first.x, grab_y - first.y);
        self.stacks.retain(|stack| !stack.blocks.is_empty());
        self.dragging = chunks;
        self.snap = self.find_snap();
        true
    }

    /// The grabbed block's top-left corner moved to (`x`, `y`); the other
    /// dragged blocks move with it.
    pub(super) fn drag_to(&mut self, x: f32, y: f32) {
        let Some(first) = self.dragging.first() else {
            return;
        };
        let (dx, dy) = (
            x - self.grab_offset.0 - first.x,
            y - self.grab_offset.1 - first.y,
        );
        for stack in &mut self.dragging {
            stack.x += dx;
            stack.y += dy;
        }
        self.snap = self.find_snap();
    }

    /// The drag ended: the grabbed blocks snap on where shown (or stay
    /// where they are), and so do the others; or all are deleted (dropped
    /// on the palette, `delete`).
    pub(super) fn drop(&mut self, delete: bool) {
        // A variable or "is" block let go over a place it fits goes in.
        let target = self.slot_target.take();
        if !delete
            && let [Stack { blocks, .. }] = self.dragging.as_slice()
            && let [id] = blocks.as_slice()
            && let Some((into, place)) = target
        {
            let id = *id;
            if self.embed(id, into, place) {
                self.dragging.clear();
                self.snap = None;
                self.deleted[id] = true;
                self.selected = vec![into];
                return;
            }
        }
        let dragged = std::mem::take(&mut self.dragging);
        let snap = self.snap.take();
        if delete {
            for stack in &dragged {
                for &id in &stack.blocks {
                    self.delete_tree(id);
                }
            }
            self.selected.retain(|id| !self.deleted[*id]);
            return;
        }
        let mut dragged = dragged.into_iter();
        let Some(grabbed) = dragged.next() else {
            return;
        };
        match snap {
            None => self.stacks.push(grabbed),
            Some(Snap::Insert { list, at }) => {
                let target = self.list_mut(list);
                let at = at.min(target.len());
                target.splice(at..at, grabbed.blocks);
            }
            Some(Snap::Before { stack }) => {
                let chunk_height = self.stack_height(&grabbed.blocks);
                let target = &mut self.stacks[stack];
                target.y -= chunk_height;
                let below = std::mem::take(&mut target.blocks);
                target.blocks = grabbed.blocks;
                target.blocks.extend(below);
            }
        }
        self.stacks.extend(dragged);
    }

    /// Marks block `id` and everything inside it deleted.
    fn delete_tree(&mut self, id: usize) {
        self.deleted[id] = true;
        let inside: Vec<usize> = self.bodies[id]
            .iter()
            .chain(&self.else_bodies[id])
            .copied()
            .collect();
        for inner in inside {
            self.delete_tree(inner);
        }
    }

    /// The window reports that the dragged block is over place `place` of
    /// block `into` (`over`), or no longer is.
    pub(super) fn hover(&mut self, into: usize, place: usize, over: bool) {
        if over {
            self.slot_target = Some((into, place));
        } else if self.slot_target == Some((into, place)) {
            self.slot_target = None;
        }
    }

    /// The block being dragged, if it is one variable or "is" block that
    /// can go into another block's place: its kind and top-left corner,
    /// for the window to see which place it is over.
    pub(super) fn dragged_value(&self) -> Option<(i32, f32, f32)> {
        let [Stack { x, y, blocks }] = self.dragging.as_slice() else {
            return None;
        };
        let [id] = blocks.as_slice() else {
            return None;
        };
        let kind = self.kinds[*id];
        (is_reporter(kind) || is_check(kind)).then_some((kind, *x, *y))
    }

    /// Puts block `id` (a variable or "is" block) into place `place` of
    /// block `into`, if it fits there. Returns whether it did.
    fn embed(&mut self, id: usize, into: usize, place: usize) -> bool {
        let kind = self.kinds[id];
        if into == id || self.deleted.get(into) != Some(&false) {
            return false;
        }
        let variable = variable_of(&self.values[id][0]);
        let condition = match self.to_block(id) {
            Block::Compare(condition) => Some(condition),
            Block::TimerCheck(check) => Some(model::Condition {
                left: None,
                right: None,
                negated: false,
                timer: Some(check),
            }),
            _ => None,
        };
        let dropped = self.to_block(id);
        if place >= CONDITION_LEFT {
            let side = place - CONDITION_LEFT;
            // A timer into a timer check's place.
            if let (Value::Condition(Some(held)), Block::TimerName { name }) =
                (&mut self.values[into][0], &dropped)
                && let Some(check) = &mut held.timer
            {
                check.timer = Some(name.clone());
                return true;
            }
            if let (Value::Condition(Some(held)), Some(variable)) =
                (&mut self.values[into][0], variable)
                && held.timer.is_none()
            {
                *(if side == 0 {
                    &mut held.left
                } else {
                    &mut held.right
                }) = Some(variable);
                return true;
            }
            return false;
        }
        let Some(slot) = self.values[into].get_mut(place) else {
            return false;
        };
        let new = match (&*slot, kind) {
            (Value::Display(_), VARIABLE_DISPLAY)
            | (Value::Prop(_), VARIABLE_PROP)
            | (Value::Screen(_), VARIABLE_SCREEN) => variable.as_ref().map(variable_value),
            (Value::Side(_), _) if is_variable(kind) => Some(Value::Side(variable)),
            (Value::Condition(_), _) if is_check(kind) => Some(Value::Condition(condition)),
            // Timers (ADR-0082): into a timer's place, or a text place.
            (Value::Timer(_), TIMER) => match &dropped {
                Block::TimerName { name } => Some(Value::Timer(Some(name.clone()))),
                _ => None,
            },
            (Value::Rich(_), TIMER | JOIN) => text_value_of(&dropped).map(Value::Rich),
            _ => None,
        };
        match new {
            Some(new) => {
                *slot = new;
                true
            }
            None => false,
        }
    }

    /// The variable or "is" block in place `place` of block `from` is
    /// pulled out: it becomes a block of its own, dragged with its top-left
    /// corner at (`x`, `y`). Returns whether there was one.
    pub(super) fn detach(&mut self, from: usize, place: usize, x: f32, y: f32) -> bool {
        let Some(values) = self.values.get_mut(from) else {
            return false;
        };
        let block = if place >= CONDITION_LEFT {
            let Value::Condition(Some(held)) = &mut values[0] else {
                return false;
            };
            // A timer check's timer (ADR-0082).
            if let Some(check) = &mut held.timer {
                check.timer.take().map(|name| Block::TimerName { name })
            } else {
                let side = if place == CONDITION_LEFT {
                    &mut held.left
                } else {
                    &mut held.right
                };
                side.take().map(Block::Variable)
            }
        } else {
            let name = match &values[0] {
                Value::Text(name) => name.clone(),
                _ => String::new(),
            };
            match values.get_mut(place) {
                Some(Value::Side(side)) => side.take().map(Block::Variable),
                Some(Value::Condition(condition)) => {
                    condition.take().map(|condition| match condition.timer {
                        Some(check) => Block::TimerCheck(check),
                        None => Block::Compare(condition),
                    })
                }
                // Timers (ADR-0082): out of a timer's place or a text place.
                Some(Value::Timer(timer)) => timer.take().map(|name| Block::TimerName { name }),
                Some(Value::Rich(text)) => match std::mem::take(text) {
                    model::TextValue::Timer { timer } => Some(Block::TimerName { name: timer }),
                    model::TextValue::Join { join } => {
                        let (left, right) = *join;
                        Some(Block::Join { left, right })
                    }
                    typed @ model::TextValue::Text(_) => {
                        *text = typed;
                        None
                    }
                },
                // "create timer": a copy of its timer, which stays.
                Some(Value::TimerSource) => Some(Block::TimerName { name }),
                _ => None,
            }
        };
        let Some(block) = block else {
            return false;
        };
        let id = self.add_block(&block);
        self.dragging = vec![Stack {
            x,
            y,
            blocks: vec![id],
        }];
        self.grab_offset = (0.0, 0.0);
        self.selected = vec![id];
        self.snap = None;
        true
    }

    /// Selects the blocks the box from (`x1`, `y1`) to (`x2`, `y2`)
    /// touches; with `add`, as well as the ones already selected.
    pub(super) fn select_in(&mut self, (x1, y1): (f32, f32), (x2, y2): (f32, f32), add: bool) {
        let (left, right) = (x1.min(x2), x1.max(x2));
        let (top, bottom) = (y1.min(y2), y1.max(y2));
        if !add {
            self.selected.clear();
        }
        for (id, corner) in self.corners().into_iter().enumerate() {
            let Some((x, y, false)) = corner else {
                continue;
            };
            // A "repeat" block counts by its bars, not the body inside.
            let width = self.width(self.kinds[id]);
            let height = if self.kinds[id] == REPEAT {
                BLOCK_HEIGHT
            } else {
                self.height(id)
            };
            let touches = x <= right && x + width >= left && y <= bottom && y + height >= top;
            if touches && !self.deleted[id] && !self.selected.contains(&id) {
                self.selected.push(id);
            }
        }
    }

    /// Deletes the selected blocks (a "repeat" block with what is inside
    /// it): the blocks under one close the gap, as in Scratch. Returns
    /// whether any were.
    pub(super) fn delete_selected(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        for id in std::mem::take(&mut self.selected) {
            if let Some((list, position)) = self.find(id) {
                self.list_mut(list).remove(position);
            }
            self.delete_tree(id);
        }
        self.stacks.retain(|stack| !stack.blocks.is_empty());
        true
    }

    /// The selected blocks, to paste later: in each list, its selected
    /// blocks (with what is inside them), in order, as a column where the
    /// first of them is. Blocks inside a selected "repeat" block come with
    /// it.
    pub(super) fn copy_selected(&self) -> CopiedBlocks {
        let corners = self.corners();
        let mut copied = Vec::new();
        for (list, _, _) in self.lists() {
            if let List::Body(owner) | List::Else(owner) = list
                && self.inside_selected(owner)
            {
                continue;
            }
            let chosen: Vec<usize> = self
                .list(list)
                .iter()
                .copied()
                .filter(|id| self.selected.contains(id))
                .collect();
            if let Some(&first) = chosen.first() {
                let (x, y, _) = corners[first].unwrap_or_default();
                copied.push((x, y, chosen.iter().map(|id| self.to_block(*id)).collect()));
            }
        }
        copied
    }

    /// Whether block `id` is selected or inside a selected "repeat" block.
    fn inside_selected(&self, id: usize) -> bool {
        self.selected.contains(&id)
            || matches!(
                self.find(id),
                Some((List::Body(owner) | List::Else(owner), _)) if self.inside_selected(owner)
            )
    }

    /// Puts copies of `copied` on the canvas, `offset` canvas units right
    /// of and below where they were, and selects them.
    pub(super) fn paste(&mut self, copied: &CopiedBlocks, offset: f32) {
        self.selected.clear();
        for (x, y, blocks) in copied {
            let ids: Vec<usize> = blocks.iter().map(|block| self.add_block(block)).collect();
            self.selected.extend(&ids);
            self.stacks.push(Stack {
                x: x + offset,
                y: y + offset,
                blocks: ids,
            });
        }
    }

    /// A value typed into block `id`: a number of slides or times (1 to
    /// 999), or seconds to one decimal (0.1 to 3600). Something that isn't
    /// a number keeps the old value. Returns whether it changed.
    pub(super) fn set_value(&mut self, id: usize, slot: usize, text: &str) -> bool {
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
        // A timer renamed: its copies follow (ADR-0082).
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
    pub(super) fn menu_of(&self, id: usize, slot: usize) -> Option<Option<Choice>> {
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
    pub(super) fn set_choice(&mut self, id: usize, slot: usize, chosen: Value) -> bool {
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
    /// renamed): every block of this macro using it follows (ADR-0082).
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

    /// Where the grabbed blocks would snap on, as their first block drawn
    /// there: its kind and top-left corner.
    pub(super) fn ghost(&self) -> Option<(i32, f32, f32)> {
        let grabbed = self.dragging.first()?;
        let first = self.kinds[*grabbed.blocks.first()?];
        let (x, y) = match self.snap? {
            Snap::Insert { list, at } => {
                let (_, x, y) = self
                    .lists()
                    .into_iter()
                    .find(|(known, _, _)| *known == list)?;
                (x, y + self.stack_height(&self.list(list)[..at]))
            }
            Snap::Before { stack } => {
                let target = &self.stacks[stack];
                (target.x, target.y - self.stack_height(&grabbed.blocks))
            }
        };
        Some((first, x, y))
    }

    /// The nearest place the grabbed blocks can snap on: under any block,
    /// or at the top of a "repeat" block's body (unless they start with a
    /// hat block); or on top of a stack (unless it starts with one).
    fn find_snap(&self) -> Option<Snap> {
        let grabbed = self.dragging.first()?;
        let first = self.kinds[*grabbed.blocks.first()?];
        // Variables, "is" blocks and "create timer" stand alone.
        if stands_alone(first) {
            return None;
        }
        let dragged_height = self.stack_height(&grabbed.blocks);
        let distance = |x: f32, y: f32| ((grabbed.x - x).powi(2) + (grabbed.y - y).powi(2)).sqrt();
        let mut best: Option<(f32, Snap)> = None;
        let mut consider = |gap: f32, snap: Snap| {
            if gap <= SNAP_DISTANCE && best.is_none_or(|(nearest, _)| gap < nearest) {
                best = Some((gap, snap));
            }
        };
        for (list, x, y) in self.lists() {
            let blocks = self.list(list);
            // Nothing stacks on a block that stands alone.
            if blocks
                .first()
                .is_some_and(|top| stands_alone(self.kinds[*top]))
            {
                continue;
            }
            if !is_hat(first) {
                if matches!(list, List::Body(_) | List::Else(_)) {
                    consider(distance(x, y), Snap::Insert { list, at: 0 });
                }
                let mut bottom = y;
                for (position, &block) in blocks.iter().enumerate() {
                    bottom += self.height(block);
                    consider(
                        distance(x, bottom),
                        Snap::Insert {
                            list,
                            at: position + 1,
                        },
                    );
                }
            }
            if let List::Stack(stack) = list
                && blocks.first().is_some_and(|top| !is_hat(self.kinds[*top]))
            {
                consider(distance(x, y - dragged_height), Snap::Before { stack });
            }
        }
        best.map(|(_, snap)| snap)
    }
}

/// What a timer or "join" block puts into a text place (ADR-0082).
fn text_value_of(block: &Block) -> Option<model::TextValue> {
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
fn variable_value(variable: &model::Variable) -> Value {
    match variable {
        model::Variable::Display(display) => Value::Display(display.clone()),
        model::Variable::Prop(prop) => Value::Prop(*prop),
        model::Variable::Screen(screen) => Value::Screen(*screen),
    }
}

/// The variable a variable block's place holds.
fn variable_of(value: &Value) -> Option<model::Variable> {
    match value {
        Value::Display(display) => Some(model::Variable::Display(display.clone())),
        Value::Prop(prop) => Some(model::Variable::Prop(*prop)),
        Value::Screen(screen) => Some(model::Variable::Screen(*screen)),
        _ => None,
    }
}

/// A variable as a block shows it: a display's label, a prop's or
/// screen's name ("" when none is chosen).
fn variable_text(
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

/// Places in a block, as the window numbers them: 0 and 1 are its own
/// places; 10 and 11 the left and right sides of the "is" block in an
/// "if"'s condition.
const CONDITION_LEFT: usize = 10;

/// Tenths of a second as a block shows them: "1", "0.5", "2.5".
fn tenths_text(tenths: u32) -> String {
    if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A canvas with one stack: "When this macro runs", then "forward 1
    /// slides", at (100, 100).
    fn canvas() -> Canvas {
        let mut canvas = Canvas::default();
        canvas.start_new(WHEN_MACRO_RUNS, 100.0, 100.0);
        canvas.drop(false);
        canvas.start_new(FORWARD, 103.0, 166.0);
        canvas.drop(false);
        canvas
    }

    #[test]
    fn a_block_dropped_under_another_snaps_on() {
        let canvas = canvas();
        assert_eq!(canvas.stacks.len(), 1, "snapped into one stack");
        assert_eq!(canvas.stacks[0].blocks, vec![0, 1]);
        let places = canvas.places();
        assert_eq!((places[1].x, places[1].y), (100.0, 164.0), "under the hat");
        assert_eq!(places[1].value, "1");
    }

    #[test]
    fn far_away_a_block_starts_its_own_stack() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 500.0, 500.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
    }

    #[test]
    fn dragging_a_block_takes_the_ones_under_it() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 100.0, 212.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0, 1, 2]);
        assert!(canvas.start_drag(1));
        canvas.drag_to(600.0, 600.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0]);
        assert_eq!(canvas.stacks[1].blocks, vec![1, 2]);
        assert_eq!((canvas.stacks[1].x, canvas.stacks[1].y), (600.0, 600.0));
    }

    #[test]
    fn hat_blocks_stay_on_top() {
        let mut canvas = canvas();
        canvas.start_new(WHEN_MACRO_RUNS, 100.0, 212.0);
        assert!(canvas.ghost().is_none());
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
        canvas.start_new(CLEAR, 100.0, 52.0);
        assert!(canvas.ghost().is_none());
    }

    #[test]
    fn a_block_snaps_on_top_of_a_stack() {
        let mut canvas = Canvas::default();
        canvas.start_new(CLEAR, 300.0, 300.0);
        canvas.drop(false);
        canvas.start_new(FORWARD, 302.0, 250.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![1, 0]);
        assert_eq!(canvas.stacks[0].y, 252.0, "the stack grows upward");
    }

    #[test]
    fn blocks_go_inside_a_repeat_block_and_it_grows() {
        let mut canvas = canvas();
        // "repeat" under "forward": at (100, 212).
        canvas.start_new(REPEAT, 100.0, 212.0);
        canvas.drop(false);
        assert_eq!(canvas.places()[2].body_height, EMPTY_BODY);
        // A block at the top of its body: 16 in, under its top bar.
        canvas.start_new(BLACK, 117.0, 261.0);
        assert!(canvas.ghost().is_some());
        canvas.drop(false);
        assert_eq!(canvas.bodies[2], vec![3]);
        let places = canvas.places();
        assert_eq!((places[3].x, places[3].y), (116.0, 260.0));
        assert_eq!(
            places[2].body_height, BLOCK_HEIGHT,
            "it grew around the block"
        );
        // A block under the "repeat" goes below its foot.
        canvas.start_new(CLEAR, 100.0, 212.0 + 48.0 + 48.0 + 24.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0, 1, 2, 4]);
        // Moving the "repeat" takes what is inside it.
        assert!(canvas.start_drag(2));
        canvas.drag_to(700.0, 700.0);
        canvas.drop(false);
        let places = canvas.places();
        assert_eq!((places[3].x, places[3].y), (716.0, 748.0));
        // Saved and read back, with the body.
        let saved = canvas.to_stacks();
        assert_eq!(
            saved[1].blocks,
            vec![
                Block::Repeat {
                    times: 3,
                    body: vec![Block::Black]
                },
                Block::Clear
            ]
        );
        assert_eq!(Canvas::from_stacks(&saved, Vec::new()).to_stacks(), saved);
    }

    #[test]
    fn values_are_kept_within_their_limits() {
        let mut canvas = Canvas::default();
        let forward = canvas.add(FORWARD);
        let wait = canvas.add(WAIT);
        let black = canvas.add(BLACK_DISPLAY);
        assert!(canvas.set_value(forward, 0, "4"));
        assert_eq!(canvas.places()[forward].value, "4");
        canvas.set_value(forward, 0, "0");
        assert_eq!(canvas.places()[forward].value, "1", "at least one slide");
        assert!(!canvas.set_value(forward, 0, "lots"), "not a number: kept");
        assert_eq!(canvas.places()[wait].value, "1", "a second to start with");
        canvas.set_value(wait, 0, "2.54");
        assert_eq!(canvas.places()[wait].value, "2.5", "to a tenth");
        canvas.set_value(wait, 0, "0");
        assert_eq!(canvas.places()[wait].value, "0.1");
        assert!(canvas.set_choice(black, 0, Value::Display("SHARP DLP PJ".into())));
        assert!(
            !canvas.set_choice(black, 0, Value::Prop(Some(1))),
            "not a prop place"
        );
        assert_eq!(
            canvas.to_block(black),
            Block::BlackDisplay {
                display: "SHARP DLP PJ".into()
            }
        );
    }

    #[test]
    fn selected_blocks_move_together() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 500.0, 500.0);
        canvas.drop(false);
        canvas.press(1, false);
        canvas.press(2, true);
        assert!(canvas.start_drag(2));
        canvas.drag_to(600.0, 700.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0], "the hat stays");
        let places = canvas.places();
        assert_eq!(
            (places[2].x, places[2].y),
            (600.0, 700.0),
            "the grabbed one"
        );
        assert_eq!((places[1].x, places[1].y), (200.0, 364.0), "moved as far");
    }

    #[test]
    fn volume_blocks_take_0_to_100_percent_and_are_kept() {
        let stacks = vec![model::BlockStack {
            x: 0,
            y: 0,
            blocks: vec![
                Block::WhenMacroRuns,
                Block::SetOutputVolume { percent: 70 },
                Block::SetSlideVolume { percent: 100 },
            ],
        }];
        let mut canvas = Canvas::from_stacks(&stacks, Vec::new());
        assert_eq!(canvas.to_stacks(), stacks);
        assert!(canvas.set_value(1, 0, "0%"));
        assert!(canvas.set_value(2, 0, "20"));
        assert!(canvas.set_value(2, 0, "150"), "at most 100");
        assert!(!canvas.set_value(2, 0, "loud"), "not a number: kept");
        assert_eq!(
            canvas.to_stacks()[0].blocks[1..],
            [
                Block::SetOutputVolume { percent: 0 },
                Block::SetSlideVolume { percent: 100 }
            ]
        );
        let new = canvas.add(SET_MONITOR_VOLUME);
        assert_eq!(canvas.values[new][0], Value::Percent(100), "100% to start");
    }

    #[test]
    fn a_box_selects_the_blocks_it_touches() {
        let mut canvas = canvas();
        canvas.widths = vec![180.0, 100.0];
        canvas.select_in((150.0, 180.0), (190.0, 190.0), false);
        assert_eq!(canvas.selected, vec![1]);
        canvas.select_in((250.0, 120.0), (260.0, 200.0), false);
        assert_eq!(canvas.selected, vec![0]);
        canvas.select_in((0.0, 0.0), (1000.0, 1000.0), true);
        assert_eq!(canvas.selected, vec![0, 1]);
    }

    #[test]
    fn deleting_a_block_closes_the_gap() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 100.0, 212.0);
        canvas.drop(false);
        canvas.press(1, false);
        assert!(canvas.delete_selected());
        assert_eq!(canvas.stacks[0].blocks, vec![0, 2]);
        assert_eq!(canvas.places()[2].y, 164.0, "moved up");
    }

    #[test]
    fn copied_blocks_paste_beside_the_originals() {
        let mut canvas = canvas();
        canvas.press(0, false);
        canvas.press(1, true);
        let copied = canvas.copy_selected();
        assert_eq!(
            copied,
            vec![(
                100.0,
                100.0,
                vec![Block::WhenMacroRuns, Block::Forward { slides: 1 }]
            )]
        );
        canvas.paste(&copied, 24.0);
        assert_eq!((canvas.stacks[1].x, canvas.stacks[1].y), (124.0, 124.0));
        assert_eq!(canvas.selected, vec![2, 3], "the copies are selected");
    }

    #[test]
    fn dropped_on_the_palette_blocks_are_deleted() {
        let mut canvas = canvas();
        assert!(canvas.start_drag(0));
        canvas.drop(true);
        assert!(canvas.stacks.is_empty());
        assert!(canvas.places().iter().all(|place| !place.shown));
    }

    #[test]
    fn the_area_the_blocks_cover() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 500.0, 500.0);
        canvas.drop(false);
        assert_eq!(canvas.bounds(), Some((100.0, 100.0, 700.0, 548.0)));
        assert_eq!(Canvas::default().bounds(), None);
    }

    #[test]
    fn prop_and_macro_blocks_keep_what_was_chosen() {
        let mut canvas = Canvas::default();
        let overlay = canvas.add(SHOW_PROP_ON);
        assert_eq!(canvas.menu_of(overlay, 0), Some(Some(Choice::Prop)));
        assert_eq!(canvas.menu_of(overlay, 1), Some(None), "a display");
        canvas.set_choice(overlay, 0, Value::Prop(Some(7)));
        canvas.set_choice(overlay, 1, Value::Display("Front".into()));
        let start = canvas.add(START_MACRO_AND_WAIT);
        canvas.set_choice(start, 0, Value::Macro(Some(3)));
        assert_eq!(
            canvas.to_block(overlay),
            Block::ShowPropOn {
                prop: Some(7),
                display: "Front".into()
            }
        );
        assert_eq!(
            canvas.to_block(start),
            Block::StartMacroAndWait { macro_id: Some(3) }
        );
        let names = canvas.places_named(&|choice, id| format!("{choice:?} {id}"), &str::to_string);
        assert_eq!(
            (names[0].value.as_str(), names[0].value2.as_str()),
            ("Prop 7", "Front")
        );
        assert_eq!(names[1].value, "Macro 3");
        // Read back, every block comes out as it went in.
        let block = canvas.to_block(overlay);
        let mut again = Canvas::default();
        let id = again.add_block(&block);
        assert_eq!(again.to_block(id), block);
    }

    #[test]
    fn screen_and_class_blocks_keep_what_was_set() {
        let mut canvas = Canvas::default();
        let screen = canvas.add(SET_SCREEN);
        canvas.set_choice(screen, 0, Value::Display("Front".into()));
        canvas.set_choice(screen, 1, Value::Screen(Some(model::ScreenChoice::Default)));
        let text = canvas.add(SET_CLASS_TEXT);
        assert!(canvas.set_value(text, 0, " title "));
        assert!(canvas.set_value(text, 1, "Good morning"));
        assert_eq!(
            canvas.to_block(screen),
            Block::SetScreen {
                display: "Front".into(),
                screen: Some(model::ScreenChoice::Default)
            }
        );
        assert_eq!(
            canvas.to_block(text),
            Block::SetClassText {
                class: "title".into(),
                text: "Good morning".into()
            }
        );
        assert_eq!(canvas.places()[screen].value2, "Default");
        let decks = canvas.add(BACK_DECKS);
        canvas.set_value(decks, 0, "2");
        assert_eq!(canvas.to_block(decks), Block::BackDecks { decks: 2 });
    }

    #[test]
    fn variables_go_into_is_blocks_and_is_blocks_into_ifs() {
        let mut canvas = Canvas::default();
        // An "if" on the canvas.
        canvas.start_new(IF, 100.0, 100.0);
        canvas.drop(false);
        // An "is not" block let go over the "if"'s condition goes in.
        canvas.start_new(IS_NOT, 150.0, 110.0);
        canvas.hover(0, 0, true);
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 1, "it went in, not onto the canvas");
        // A prop variable into its left side, a display into its right.
        let prop = canvas.start_new(VARIABLE_PROP, 0.0, 0.0);
        canvas.set_choice(prop, 0, Value::Prop(Some(7)));
        canvas.hover(0, CONDITION_LEFT, true);
        canvas.drop(false);
        let display = canvas.start_new(VARIABLE_DISPLAY, 0.0, 0.0);
        canvas.set_choice(display, 0, Value::Display("Front".into()));
        canvas.hover(0, CONDITION_LEFT + 1, true);
        canvas.drop(false);
        let condition = model::Condition {
            left: Some(model::Variable::Prop(Some(7))),
            right: Some(model::Variable::Display("Front".into())),
            negated: true,
            timer: None,
        };
        assert_eq!(
            canvas.to_block(0),
            Block::If {
                condition: Some(condition.clone()),
                body: Vec::new()
            }
        );
        let shown = canvas.places()[0].condition.clone().expect("a condition");
        assert_eq!(
            (shown.left_kind, shown.right.as_str()),
            (VARIABLE_PROP, "Front")
        );
        // Pulled out again: the display becomes a block of its own.
        assert!(canvas.detach(0, CONDITION_LEFT + 1, 300.0, 300.0));
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
        assert_eq!(
            canvas.to_block(canvas.stacks[1].blocks[0]),
            Block::Variable(model::Variable::Display("Front".into()))
        );
        // A variable doesn't go where it doesn't fit (an "if"'s condition).
        let other = canvas.start_new(VARIABLE_SCREEN, 0.0, 0.0);
        canvas.hover(0, 0, true);
        canvas.drop(false);
        assert!(!canvas.deleted[other], "left on the canvas");
    }

    #[test]
    fn a_variable_fills_a_matching_menu() {
        let mut canvas = Canvas::default();
        canvas.start_new(SHOW_PROP_ON, 100.0, 100.0);
        canvas.drop(false);
        let display = canvas.start_new(VARIABLE_DISPLAY, 0.0, 0.0);
        canvas.set_choice(display, 0, Value::Display("Front".into()));
        // Not the prop's place...
        canvas.hover(0, 0, true);
        canvas.drop(false);
        assert!(!canvas.deleted[display]);
        // ...but the display's.
        assert!(canvas.start_drag(display));
        canvas.hover(0, 1, true);
        canvas.drop(false);
        assert_eq!(
            canvas.to_block(0),
            Block::ShowPropOn {
                prop: None,
                display: "Front".into()
            }
        );
    }

    #[test]
    fn if_else_blocks_hold_two_stacks() {
        let mut canvas = Canvas::default();
        canvas.start_new(IF_ELSE, 100.0, 100.0);
        canvas.drop(false);
        // The first stack: inside, under the top bar.
        canvas.start_new(BLACK, 116.0, 148.0);
        canvas.drop(false);
        // The second: under the first, past the "else" bar.
        let else_y = 100.0 + 48.0 + 48.0 + 40.0;
        canvas.start_new(CLEAR, 116.0, else_y);
        canvas.drop(false);
        assert_eq!(
            canvas.to_block(0),
            Block::IfElse {
                condition: None,
                body: vec![Block::Black],
                else_body: vec![Block::Clear]
            }
        );
        let saved = canvas.to_stacks();
        assert_eq!(Canvas::from_stacks(&saved, Vec::new()).to_stacks(), saved);
    }

    #[test]
    fn a_block_dragged_back_into_an_if_lines_up_with_its_body() {
        let mut canvas = Canvas::default();
        canvas.start_new(IF_ELSE, 100.0, 100.0);
        canvas.drop(false);
        canvas.start_new(BLACK, 116.0, 148.0);
        canvas.drop(false);
        let else_y = 100.0 + 48.0 + 48.0 + 40.0;
        canvas.start_new(CLEAR, 116.0, else_y);
        canvas.drop(false);
        let black = 1;
        assert_eq!(
            (canvas.places()[black].x, canvas.places()[black].y),
            (116.0, 148.0)
        );
        // Pulled out a little and let go near its place: back in line.
        canvas.press(black, false);
        assert!(canvas.start_drag(black));
        canvas.drag_to(130.0, 160.0);
        canvas.drop(false);
        let place = &canvas.places()[black];
        assert_eq!((place.x, place.y), (116.0, 148.0));
    }

    #[test]
    fn timers_are_dragged_out_of_create_timer_and_dropped_into_blocks() {
        let mut canvas = Canvas::default();
        let create = canvas.add(CREATE_TIMER);
        canvas.set_value(create, 0, "service");
        // Dragging the timer out of "create timer" makes a copy; it stays.
        assert!(canvas.detach(create, 1, 0.0, 0.0));
        let copy = *canvas.dragging[0].blocks.first().expect("a copy");
        assert_eq!(
            canvas.to_block(copy),
            Block::TimerName {
                name: "service".into()
            }
        );
        assert_eq!(canvas.values[create][1], Value::TimerSource);
        // Into a countdown's timer place.
        let count = canvas.add(COUNT_UNTIL_KEEP);
        canvas.hover(count, 0, true);
        canvas.drop(false);
        assert_eq!(
            canvas.to_block(count),
            Block::CountDown {
                timer: Some("service".into()),
                time: "11:00 AM".into(),
                until: true,
                keep_going: true
            }
        );
        // Renaming the timer renames it where it is used.
        canvas.set_value(create, 0, "doors");
        assert_eq!(canvas.values[count][0], Value::Timer(Some("doors".into())));
        // Pulled back out of the countdown.
        assert!(canvas.detach(count, 0, 0.0, 0.0));
        assert_eq!(canvas.values[count][0], Value::Timer(None));
    }

    #[test]
    fn text_takes_typed_words_a_timer_or_a_join() {
        let mut canvas = Canvas::default();
        let create = canvas.add(CREATE_TIMER);
        canvas.set_value(create, 0, "service");
        let join = canvas.start_new(JOIN, 300.0, 300.0);
        canvas.drop(false);
        canvas.set_value(join, 0, "Starts in");
        assert!(canvas.detach(create, 1, 0.0, 0.0));
        canvas.hover(join, 1, true);
        canvas.drop(false);
        let text = canvas.add(SET_CLASS_TEXT);
        canvas.set_value(text, 0, "clock");
        // The join into the class block's text.
        canvas.press(join, false);
        assert!(canvas.start_drag(join));
        canvas.hover(text, 1, true);
        canvas.drop(false);
        assert_eq!(
            canvas.to_block(text),
            Block::SetClassText {
                class: "clock".into(),
                text: model::TextValue::Join {
                    join: Box::new((
                        "Starts in".into(),
                        model::TextValue::Timer {
                            timer: "service".into()
                        }
                    ))
                }
            }
        );
        assert_eq!(canvas.places()[text].value2, "join Starts in service");
        assert_eq!(canvas.places()[text].value2_kind, JOIN);
        // Typed text is still typed.
        let plain = canvas.add(SET_CLASS_TEXT);
        assert!(canvas.set_value(plain, 1, "Welcome"));
        assert_eq!(canvas.places()[plain].value2_kind, -1);
    }

    #[test]
    fn timer_checks_go_into_ifs_and_create_timer_stands_alone() {
        let mut canvas = Canvas::default();
        canvas.start_new(IF, 100.0, 100.0);
        canvas.drop(false);
        let check = canvas.start_new(TIMER_DONE, 0.0, 0.0);
        canvas.hover(0, 0, true);
        canvas.drop(false);
        assert!(canvas.deleted[check]);
        // A timer into the check, now in the "if".
        let create = canvas.add(CREATE_TIMER);
        canvas.set_value(create, 0, "service");
        assert!(canvas.detach(create, 1, 0.0, 0.0));
        canvas.hover(0, CONDITION_LEFT, true);
        canvas.drop(false);
        let Block::If {
            condition: Some(condition),
            ..
        } = canvas.to_block(0)
        else {
            panic!("an if with a condition");
        };
        assert_eq!(
            condition.timer,
            Some(model::TimerCondition {
                timer: Some("service".into()),
                running: false
            })
        );
        assert_eq!(
            canvas.places()[0]
                .condition
                .as_ref()
                .map(|shown| shown.timer_check),
            Some(0)
        );
        // Nothing snaps under "create timer".
        let mut canvas = Canvas::default();
        canvas.start_new(CREATE_TIMER, 100.0, 100.0);
        canvas.drop(false);
        canvas.start_new(BLACK, 100.0, 164.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
    }

    #[test]
    fn seconds_show_to_a_tenth() {
        assert_eq!(tenths_text(10), "1");
        assert_eq!(tenths_text(5), "0.5");
        assert_eq!(tenths_text(25), "2.5");
    }
}
