//! What the Macros tab remembers.

use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::selection::CopiedBlocks;
use crate::controller::macros::running::Running;
use crate::controller::macros::timers;
use crate::ui::MacroBlock;
use database::MacroId;
use model::MacroSymbol;
use slint::VecModel;
use std::rc::Rc;

/// A macro as the list shows it.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) id: MacroId,
    pub(crate) name: String,
    pub(crate) symbol: MacroSymbol,
    pub(crate) pinned: bool,
    /// Its hotkey, as kept (ADR-0015).
    pub(crate) hotkey: Option<String>,
}

/// Whose key Settings → Hotkeys is recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recording {
    /// A macro's hotkey (ADR-0015).
    Macro(MacroId),
    /// A command's key: its place in `crate::commands::COMMANDS`
    /// (ADR-0015).
    Command(usize),
}

/// What the name-and-symbol dialog is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialog {
    /// + was clicked: a new macro.
    New,
    /// Right-click → Change Symbol…: this macro.
    Edit(MacroId),
}

/// The Macros tab's state.
#[derive(Default)]
pub(crate) struct MacrosState {
    /// The macros, as listed (read at startup, for the pinned ones).
    pub(crate) list: Vec<Entry>,
    /// The tab has been opened (it opens the first macro then).
    pub(crate) opened: bool,
    /// The macro shown on the canvas.
    pub(crate) selected: Option<MacroId>,
    /// The name-and-symbol dialog, while open.
    pub(crate) dialog: Option<Dialog>,
    pub(crate) canvas: Canvas,
    /// What the palette's blocks' menus chose, for the blocks dragged out
    /// of it.
    pub(crate) palette: crate::controller::macros::canvas::palette::PaletteChoices,
    /// The window's rows, one per block id, changed in place so the block
    /// being dragged keeps the mouse.
    pub(crate) rows: Rc<VecModel<MacroBlock>>,
    /// The window shows `rows` (given to it once).
    pub(crate) attached: bool,
    /// Blocks copied with ⌘C, and how many times they were pasted since.
    pub(crate) clipboard: Option<CopiedBlocks>,
    pub(crate) pastes: u32,
    /// Each macro's undo history of its blocks (ADR-0014), kept while
    /// OpenPresenter runs.
    pub(crate) histories: std::collections::HashMap<
        MacroId,
        crate::controller::history::History<Vec<model::BlockStack>>,
    >,
    /// The macros running now, and the last run's number.
    pub(crate) running: Vec<Running>,
    pub(crate) next_run: u64,
    /// The props the prop blocks offer (ADR-0014), and the screens the
    /// screen block offers (ADR-0014): id and name, read when the tab
    /// opens.
    pub(crate) props: Vec<(database::DesignId, String)>,
    pub(crate) screens: Vec<(database::DesignId, String)>,
    /// The timers the timer blocks offer (ADR-0014): the Show tab's, id
    /// and name, read when the tab opens.
    pub(crate) timer_names: Vec<(database::TimerId, String)>,
    /// Settings → Hotkeys (ADR-0015): the macro or command whose
    /// key is being recorded, and the macros whose hotkey another app has.
    pub(crate) recording: Option<Recording>,
    /// The classes whose text boxes show a timer (ADR-0014).
    pub(crate) timers: timers::Timers,
    pub(crate) refused: Vec<MacroId>,
}
