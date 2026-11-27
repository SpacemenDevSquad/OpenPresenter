//! The Macros tab (Phase 11, ADR-0064 to ADR-0068): the macro list, the
//! block canvas, and running macros.
//!
//! Macros are made of blocks snapped together, as in Scratch (the canvas's
//! rules are in [`canvas`]). Each macro is kept in the library database
//! with its blocks, saved whenever they change. Clicking a pinned macro in
//! the Show tab runs it ([`run`]): every stack that starts with "When this
//! macro runs" runs at once, step by step, waiting where a "Wait" block
//! says to. A running macro is lit, and can't be started again until it is
//! done.

mod canvas;
mod hotkeys;
mod run;
mod timers;

use super::Controller;
use super::library::Pending;
use crate::ui::{MacroBlock, MacroEntry, Macros};
use canvas::{Canvas, Choice, CopiedBlocks, Value};
use database::{DesignKind, MacroId};
use model::{Macro, MacroSymbol};
use protocol::Command;
use run::{Action, Runner};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How far (canvas units) pasted blocks go from the copied ones.
const PASTE_OFFSET: f32 = 24.0;
/// A new macro's name.
const NEW_NAME: &str = "Untitled Macro";
/// The shortest time a clicked macro stays lit, so even one that is done
/// at once visibly flashes (and a double click can't run it twice).
const SHORTEST_LIGHT: Duration = Duration::from_millis(400);

/// A running macro: its stacks being run (each with the timer of the
/// "Wait" it is in, if any), and when it started.
struct Running {
    /// Which run (a macro can run more than once at the same time).
    run: u64,
    macro_id: MacroId,
    /// Started from its pinned button (lit, and not started again from
    /// there until done); otherwise by a block.
    from_pin: bool,
    started: Instant,
    stacks: Vec<(Option<Runner>, slint::Timer)>,
    /// Keeps it lit until [`SHORTEST_LIGHT`] has passed, once done.
    linger: slint::Timer,
    /// A run's stack waiting for this one to finish ("start macro X and
    /// wait for finish").
    notify: Option<(u64, usize)>,
}

/// The most macro runs at once: a macro that starts itself stops here
/// rather than forever.
const MOST_RUNS: usize = 32;

/// A macro as the list shows it.
#[derive(Debug, Clone)]
struct Entry {
    id: MacroId,
    name: String,
    symbol: MacroSymbol,
    pinned: bool,
    /// Its hotkey, as kept (ADR-0074).
    hotkey: Option<String>,
}

/// Whose key Settings → Hotkeys is recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Recording {
    /// A macro's hotkey (ADR-0074).
    Macro(MacroId),
    /// A command's key: its place in `crate::commands::COMMANDS`
    /// (ADR-0075).
    Command(usize),
}

/// What the name-and-symbol dialog is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    /// + was clicked: a new macro.
    New,
    /// Right-click → Change Symbol…: this macro.
    Edit(MacroId),
}

/// Settings key: "list" shows pinned macros as a list (a grid otherwise).
const PINNED_LAYOUT_SETTING: &str = "macros.pinned_layout";

/// The Macros tab's state.
#[derive(Default)]
pub(super) struct MacrosState {
    /// The macros, as listed (read at startup, for the pinned ones).
    list: Vec<Entry>,
    /// The tab has been opened (it opens the first macro then).
    opened: bool,
    /// The macro shown on the canvas.
    selected: Option<MacroId>,
    /// The name-and-symbol dialog, while open.
    dialog: Option<Dialog>,
    canvas: Canvas,
    /// The window's rows, one per block id, changed in place so the block
    /// being dragged keeps the mouse.
    rows: Rc<VecModel<MacroBlock>>,
    /// The window shows `rows` (given to it once).
    attached: bool,
    /// Blocks copied with ⌘C, and how many times they were pasted since.
    clipboard: Option<CopiedBlocks>,
    pastes: u32,
    /// Each macro's undo history of its blocks (ADR-0072), kept while
    /// OpenPresenter runs.
    histories: std::collections::HashMap<MacroId, super::history::History<Vec<model::BlockStack>>>,
    /// The macros running now, and the last run's number.
    running: Vec<Running>,
    next_run: u64,
    /// The props the prop blocks offer (ADR-0069), and the screens the
    /// screen block offers (ADR-0070): id and name, read when the tab
    /// opens.
    props: Vec<(database::DesignId, String)>,
    screens: Vec<(database::DesignId, String)>,
    /// Settings → Hotkeys (ADR-0074, ADR-0075): the macro or command whose
    /// key is being recorded, and the macros whose hotkey another app has.
    pub(super) recording: Option<Recording>,
    /// The macros' timers, and the classes showing them (ADR-0082).
    timers: timers::Timers,
    refused: Vec<MacroId>,
}

impl Controller {
    /// At startup: reads the macros (the Show tab shows the pinned ones)
    /// and how pinned macros are shown.
    pub(super) fn load_macros(&mut self) {
        self.macros.list = self
            .database()
            .map(|database| match database.macros() {
                Ok(macros) => macros
                    .into_iter()
                    .map(|(id, found)| Entry {
                        id,
                        name: found.name,
                        symbol: found.symbol,
                        pinned: found.pinned,
                        hotkey: found.hotkey,
                    })
                    .collect(),
                Err(error) => {
                    tracing::warn!(%error, "couldn't read the macros");
                    Vec::new()
                }
            })
            .unwrap_or_default();
        let grid = self
            .database()
            .and_then(|database| database.setting(PINNED_LAYOUT_SETTING).ok().flatten())
            .is_none_or(|layout| layout != "list");
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Macros>().set_pinned_grid(grid);
        }
        self.show_macro_list();
        self.register_hotkeys();
    }

    /// The Macros tab opened: the first macro opens the first time.
    pub fn macros_shown(&mut self) {
        if !self.macros.opened {
            self.macros.opened = true;
            let first = self.macros.list.first().map(|entry| entry.id);
            self.open_macro(first);
        }
        self.show_macro_choices();
        self.show_macro_list();
        self.show_macro_canvas();
    }

    /// The + above the macro list: asks for the new macro's name and
    /// symbol.
    pub fn macros_add(&mut self) {
        let name = self.free_macro_name(NEW_NAME);
        self.open_macro_dialog(
            Dialog::New,
            "New Macro",
            &name,
            MacroSymbol::default(),
            "Create",
        );
    }

    /// Right-click → Change Symbol…: the dialog, for this macro.
    pub fn macros_change_symbol(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index).cloned() else {
            return;
        };
        self.open_macro_dialog(
            Dialog::Edit(entry.id),
            "Change Symbol",
            &entry.name,
            entry.symbol,
            "Done",
        );
    }

    fn open_macro_dialog(
        &mut self,
        dialog: Dialog,
        title: &str,
        name: &str,
        symbol: MacroSymbol,
        button: &str,
    ) {
        self.macros.dialog = Some(dialog);
        if let Some(ui) = self.ui.upgrade() {
            let macros = ui.global::<Macros>();
            macros.set_dialog_title(title.into());
            macros.set_dialog_name(name.into());
            macros.set_dialog_symbol(symbol.index() as i32);
            macros.set_dialog_button(button.into());
            macros.set_dialog_open(true);
        }
    }

    /// The dialog's Create (or Done): a new macro with this name and
    /// symbol, opened; or the edited macro's new name and symbol. An empty
    /// name keeps the old one (or the usual new name).
    pub fn macros_dialog_done(&mut self, name: &str, symbol: i32) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Macros>().set_dialog_open(false);
        }
        let symbol = MacroSymbol::from_index(usize::try_from(symbol).unwrap_or_default());
        let name = name.trim();
        match self.macros.dialog.take() {
            Some(Dialog::New) => {
                let name = if name.is_empty() {
                    self.free_macro_name(NEW_NAME)
                } else {
                    name.to_string()
                };
                self.add_macro(Macro {
                    name,
                    symbol,
                    ..Macro::default()
                });
            }
            Some(Dialog::Edit(id)) => self.change_macro(id, |found| {
                if !name.is_empty() {
                    found.name = name.to_string();
                }
                found.symbol = symbol;
            }),
            None => {}
        }
    }

    /// The dialog's Cancel.
    pub fn macros_dialog_cancel(&mut self) {
        self.macros.dialog = None;
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Macros>().set_dialog_open(false);
        }
    }

    /// Right-click → Pin (or Unpin): the macro shows in the Show tab's
    /// Macros area (or not).
    pub fn macros_toggle_pin(&mut self, index: usize) {
        if let Some(entry) = self.macros.list.get(index) {
            let pinned = !entry.pinned;
            self.change_macro(entry.id, |found| found.pinned = pinned);
        }
    }

    /// Settings → Macros: pinned macros as a grid (or a list).
    pub fn macros_set_pinned_grid(&mut self, grid: bool) {
        if let Some(database) = self.database()
            && let Err(error) =
                database.set_setting(PINNED_LAYOUT_SETTING, if grid { "grid" } else { "list" })
        {
            tracing::warn!(%error, "couldn't save the pinned macros' layout");
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Macros>().set_pinned_grid(grid);
        }
    }

    /// A macro of the list was clicked: it is shown on the canvas.
    pub fn macros_select(&mut self, index: usize) {
        let id = self.macros.list.get(index).map(|entry| entry.id);
        if id.is_some() && id != self.macros.selected {
            self.open_macro(id);
        }
        self.show_macro_list();
    }

    /// A macro was renamed (in place). An empty name keeps the old one.
    pub fn macros_rename(&mut self, index: usize, name: &str) {
        let name = name.trim().to_string();
        match self.macros.list.get(index) {
            Some(entry) if !name.is_empty() && name != entry.name => {
                self.change_macro(entry.id, |found| found.name = name);
            }
            _ => self.show_macro_list(),
        }
    }

    /// Right-click → Duplicate: a copy named `Name [1]`, opened (not
    /// pinned).
    pub fn macros_duplicate(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index).cloned() else {
            return;
        };
        let Some(mut copy) = self.read_macro(entry.id) else {
            return;
        };
        copy.name = self.free_macro_name(&entry.name);
        copy.pinned = false;
        // A hotkey runs one macro.
        copy.hotkey = None;
        self.add_macro(copy);
    }

    /// Right-click → Delete: asks first (macros have no undo).
    pub fn macros_delete(&mut self, index: usize) {
        let Some(entry) = self.macros.list.get(index).cloned() else {
            return;
        };
        self.open_confirm_dialog(
            &format!("Delete “{}”?", entry.name),
            "This can't be undone.",
            "Delete",
            Pending::DeleteMacro(entry.id),
        );
    }

    /// "Delete" was confirmed: the macro is deleted, and the next one (or
    /// the one before) is opened.
    pub(super) fn delete_macro(&mut self, id: MacroId) {
        if let Some(database) = self.database()
            && let Err(error) = database.delete_macro(id)
        {
            super::show_error("Couldn't delete the macro", &error.to_string());
            return;
        }
        let list = &mut self.macros.list;
        let Some(index) = list.iter().position(|entry| entry.id == id) else {
            return;
        };
        list.remove(index);
        self.forget_timers(id);
        // Its hotkey is free again.
        self.register_hotkeys();
        let list = &mut self.macros.list;
        if self.macros.selected == Some(id) {
            let next = list
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|before| list.get(before)))
                .map(|entry| entry.id);
            self.open_macro(next);
        }
        self.show_macro_list();
    }

    /// A block was dragged out of the palette: a new one, dragged with its
    /// top-left corner at (`x`, `y`) on the canvas. Only with a macro open.
    pub fn macros_start_new(&mut self, kind: i32, x: f32, y: f32) {
        if self.macros.selected.is_none() {
            return;
        }
        self.macros.canvas.start_new(kind, x, y);
        self.show_macro_canvas();
    }

    /// Block `id` started being dragged (with the blocks under it).
    pub fn macros_drag_start(&mut self, id: usize) {
        if self.macros.canvas.start_drag(id) {
            self.show_macro_canvas();
        }
    }

    /// The dragged blocks moved to (`x`, `y`) on the canvas.
    pub fn macros_drag_to(&mut self, x: f32, y: f32) {
        self.macros.canvas.drag_to(x, y);
        self.show_macro_canvas();
    }

    /// The drag ended; `delete` if it ended on the palette. The macro is
    /// saved.
    pub fn macros_drop(&mut self, delete: bool) {
        if self.macros.canvas.dragging.is_empty() {
            return;
        }
        self.macros.canvas.drop(delete);
        self.show_macro_canvas();
        self.save_canvas();
    }

    /// Block `id` was pressed: selected (or, with `add`, ⌘ or Shift held,
    /// added to the selection or taken out).
    pub fn macros_press(&mut self, id: usize, add: bool) {
        self.macros.canvas.press(id, add);
        self.show_macro_canvas();
    }

    /// A box was dragged on empty canvas from (`x1`, `y1`) to (`x2`, `y2`):
    /// the blocks it touches are selected (added to the selection with
    /// `add`).
    pub fn macros_select_in(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, add: bool) {
        self.macros.canvas.select_in((x1, y1), (x2, y2), add);
        self.show_macro_canvas();
    }

    /// ⌘Delete (Delete on Windows and Linux): the selected blocks are
    /// deleted.
    pub fn macros_delete_blocks(&mut self) {
        if self.macros.canvas.delete_selected() {
            self.show_macro_canvas();
            self.save_canvas();
        }
    }

    /// ⌘C: the selected blocks are copied.
    pub fn macros_copy_blocks(&mut self) {
        let copied = self.macros.canvas.copy_selected();
        if !copied.is_empty() {
            self.macros.clipboard = Some(copied);
            self.macros.pastes = 0;
        }
    }

    /// ⌘X: the selected blocks are copied, then deleted.
    pub fn macros_cut_blocks(&mut self) {
        self.macros_copy_blocks();
        self.macros_delete_blocks();
    }

    /// ⌘V: copies of the copied blocks go a little right of and below
    /// where they were (further each time), and are selected.
    pub fn macros_paste_blocks(&mut self) {
        let Some(copied) = self.macros.clipboard.clone() else {
            return;
        };
        if self.macros.selected.is_none() {
            return;
        }
        self.macros.pastes += 1;
        self.macros
            .canvas
            .paste(&copied, PASTE_OFFSET * self.macros.pastes as f32);
        self.show_macro_canvas();
        self.save_canvas();
    }

    /// ⌘D: the selected blocks are copied and pasted at once (what was
    /// copied before stays copied).
    pub fn macros_duplicate_blocks(&mut self) {
        let copied = self.macros.canvas.copy_selected();
        if copied.is_empty() {
            return;
        }
        self.macros.canvas.paste(&copied, PASTE_OFFSET);
        self.show_macro_canvas();
        self.save_canvas();
    }

    /// The palette measured how wide a block of `kind` is drawn (for
    /// selecting with a box and for how far the view pans).
    pub fn macros_block_width(&mut self, kind: i32, width: f32) {
        let Ok(index) = usize::try_from(kind) else {
            return;
        };
        let widths = &mut self.macros.canvas.widths;
        if widths.len() <= index {
            widths.resize(index + 1, 0.0);
        }
        widths[index] = width;
    }

    /// A value typed into block `id` in place `slot` (a number of slides,
    /// decks, times or seconds, where something else keeps the old one; or
    /// text, such as a class name).
    pub fn macros_set_value(&mut self, id: usize, slot: usize, text: &str) {
        let changed = self.macros.canvas.set_value(id, slot, text);
        // Shown again either way, so a value that wasn't taken goes back.
        self.show_macro_canvas();
        if changed {
            self.save_canvas();
        }
    }

    /// Something was chosen from block `id`'s menu in place `slot`: entry
    /// `index` of the displays, macros or props it offers.
    pub fn macros_choose(&mut self, id: usize, slot: usize, index: usize) {
        let chosen =
            match self.macros.canvas.menu_of(id, slot) {
                Some(None) => self
                    .displays
                    .iter()
                    .filter(|display| display.added)
                    .nth(index)
                    .map(|display| Value::Display(display.label.clone())),
                Some(Some(Choice::Macro)) => self
                    .macros
                    .list
                    .get(index)
                    .map(|entry| Value::Macro(Some(entry.id))),
                Some(Some(Choice::Prop)) => self
                    .macros
                    .props
                    .get(index)
                    .map(|(prop, _)| Value::Prop(Some(*prop))),
                // "Default" first, then the screens.
                Some(Some(Choice::Screen)) => match index.checked_sub(1) {
                    None => Some(Value::Screen(Some(model::ScreenChoice::Default))),
                    Some(index) => self.macros.screens.get(index).map(|(screen, _)| {
                        Value::Screen(Some(model::ScreenChoice::Screen(*screen)))
                    }),
                },
                None => None,
            };
        if let Some(chosen) = chosen
            && self.macros.canvas.set_choice(id, slot, chosen)
        {
            self.show_macro_canvas();
            self.save_canvas();
        }
    }

    /// The window reports that the dragged variable or "is" block is over
    /// place `place` of block `id` (`over`), or no longer is (ADR-0071).
    pub fn macros_hover(&mut self, id: usize, place: usize, over: bool) {
        self.macros.canvas.hover(id, place, over);
    }

    /// The variable or "is" block in place `place` of block `id` is being
    /// dragged out, its top-left corner at (`x`, `y`) on the canvas.
    pub fn macros_detach(&mut self, id: usize, place: usize, x: f32, y: f32) {
        if self.macros.canvas.detach(id, place, x, y) {
            self.show_macro_canvas();
        }
    }

    /// The props the prop blocks offer, and the macros the start blocks
    /// offer.
    fn show_macro_choices(&mut self) {
        self.macros.props = self
            .database()
            .and_then(|database| database.design_names(DesignKind::Prop).ok())
            .unwrap_or_default();
        self.macros.screens = self
            .database()
            .and_then(|database| database.design_names(DesignKind::Screen).ok())
            .unwrap_or_default();
        if let Some(ui) = self.ui.upgrade() {
            let macros = ui.global::<Macros>();
            let props: Vec<SharedString> = self
                .macros
                .props
                .iter()
                .map(|(_, name)| name.as_str().into())
                .collect();
            macros.set_prop_names(ModelRc::new(VecModel::from(props)));
            let screens: Vec<SharedString> = std::iter::once("Default".into())
                .chain(
                    self.macros
                        .screens
                        .iter()
                        .map(|(_, name)| SharedString::from(name.as_str())),
                )
                .collect();
            macros.set_screen_names(ModelRc::new(VecModel::from(screens)));
        }
    }

    /// The displays the display blocks offer: those added in Settings →
    /// Displays.
    pub(super) fn show_macro_displays(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let names: Vec<SharedString> = self
                .displays
                .iter()
                .filter(|display| display.added)
                .map(|display| self.display_name(&display.label).into())
                .collect();
            ui.global::<Macros>()
                .set_display_names(ModelRc::new(VecModel::from(names)));
        }
    }

    /// A pinned macro was clicked (its place among the pinned ones): it
    /// runs, unless a run started from its pinned button is still going
    /// (no double runs from a panicked double click). Runs started by
    /// blocks don't count: they are separate.
    pub fn macros_run_pinned(&mut self, index: usize) {
        let Some(id) = self
            .macros
            .list
            .iter()
            .filter(|entry| entry.pinned)
            .nth(index)
            .map(|entry| entry.id)
        else {
            return;
        };
        if self
            .macros
            .running
            .iter()
            .any(|run| run.macro_id == id && run.from_pin)
        {
            return;
        }
        self.start_run(id, true, None);
    }

    /// Starts a run of macro `id` (from its pinned button, or a block);
    /// when it is done, stack `notify` of another run carries on. Returns
    /// whether it started.
    fn start_run(&mut self, id: MacroId, from_pin: bool, notify: Option<(u64, usize)>) -> bool {
        if self.macros.running.len() >= MOST_RUNS {
            tracing::warn!(
                macro_id = id,
                "too many macros running at once; not started"
            );
            return false;
        }
        let Some(found) = self.read_macro(id) else {
            tracing::warn!(macro_id = id, "a macro to start isn't there");
            return false;
        };
        self.start_stacks(id, run::runnable(&found.stacks), from_pin, notify)
    }

    /// Starts a run of macro `id` running `runners` (its stacks that start
    /// on what happened: "When this macro runs", or "When timer T ends").
    fn start_stacks(
        &mut self,
        id: MacroId,
        runners: Vec<Vec<model::Block>>,
        from_pin: bool,
        notify: Option<(u64, usize)>,
    ) -> bool {
        if self.macros.running.len() >= MOST_RUNS {
            tracing::warn!(
                macro_id = id,
                "too many macros running at once; not started"
            );
            return false;
        }
        self.macros.next_run += 1;
        let run = self.macros.next_run;
        tracing::info!(macro_id = id, stacks = runners.len(), "running a macro");
        self.macros.running.push(Running {
            run,
            macro_id: id,
            from_pin,
            started: Instant::now(),
            stacks: runners
                .into_iter()
                .map(|blocks| (Some(Runner::new(blocks)), slint::Timer::default()))
                .collect(),
            linger: slint::Timer::default(),
            notify,
        });
        self.show_macro_list();
        let count = self
            .macros
            .running
            .last()
            .map_or(0, |found| found.stacks.len());
        for stack in 0..count {
            self.continue_macro(run, stack);
        }
        self.finish_macro_if_done(run);
        true
    }

    /// Carries on running stack `stack` of run `run` until it waits (a
    /// "Wait" block, or a macro it waits for) or is done.
    fn continue_macro(&mut self, run: u64, stack: usize) {
        loop {
            let Some(macro_id) = self
                .macros
                .running
                .iter()
                .find(|found| found.run == run)
                .map(|found| found.macro_id)
            else {
                return;
            };
            // What conditions are checked against, as things are now.
            let facts = self.condition_facts(macro_id);
            let Some(running) = self
                .macros
                .running
                .iter_mut()
                .find(|found| found.run == run)
            else {
                return;
            };
            let Some((Some(runner), timer)) = running.stacks.get_mut(stack) else {
                return;
            };
            let Some(action) = runner.next_action(&|condition| facts.holds(condition)) else {
                running.stacks[stack].0 = None;
                self.finish_macro_if_done(run);
                return;
            };
            match action {
                Action::Wait(duration) => {
                    timer.start(slint::TimerMode::SingleShot, duration, move || {
                        crate::with_controller(|controller| controller.continue_macro(run, stack));
                    });
                    return;
                }
                Action::End => {
                    // Every stack of this run stops (and its waits).
                    for (runner, timer) in &mut running.stacks {
                        *runner = None;
                        timer.stop();
                    }
                    self.finish_macro_if_done(run);
                    return;
                }
                Action::StartMacro { macro_id: None, .. } => {
                    tracing::warn!("a start macro block has no macro chosen");
                }
                Action::StartMacro {
                    macro_id: Some(id),
                    wait,
                } => {
                    let notify = wait.then_some((run, stack));
                    // Waiting: this stack carries on when that run is done.
                    if self.start_run(id, false, notify) && wait {
                        return;
                    }
                }
                // Timers belong to their macro (ADR-0082).
                Action::Timer { timer, does } => self.timer_action(macro_id, timer, does),
                Action::ClassText { class, text } if !class.is_empty() => {
                    self.set_class_text(macro_id, class, text);
                }
                other => self.perform(other),
            }
        }
    }

    /// What "if" blocks' conditions are checked against (ADR-0071).
    fn condition_facts(&self, macro_id: MacroId) -> run::Facts {
        run::Facts {
            timers: self.timer_facts(macro_id),
            props: self.props_on_screen.clone(),
            displays: self
                .displays
                .iter()
                .filter(|display| display.added)
                .map(|display| display.label.clone())
                .collect(),
            screens: self
                .database()
                .and_then(|database| database.display_screens().ok())
                .unwrap_or_default(),
        }
    }

    /// Does what a running macro says.
    fn perform(&mut self, action: Action) {
        match action {
            Action::Forward(slides) => {
                for _ in 0..slides {
                    self.next();
                }
            }
            Action::Back(slides) => {
                for _ in 0..slides {
                    self.previous();
                }
            }
            Action::Black(None) => self.link.send(Command::SetBlack { on: true }),
            Action::Clear(None) => self.link.send(Command::SetBlack { on: false }),
            Action::Black(Some(display)) | Action::Clear(Some(display)) if display.is_empty() => {
                tracing::warn!("a display block has no display chosen");
            }
            Action::Black(Some(display)) => {
                self.link
                    .send(Command::SetDisplayBlack { display, on: true });
            }
            Action::Clear(Some(display)) => {
                self.link
                    .send(Command::SetDisplayBlack { display, on: false });
            }
            Action::ShowProp { prop: None, .. } | Action::HideProp { prop: None, .. } => {
                tracing::warn!("a prop block has no prop chosen");
            }
            Action::ShowProp { display, .. } | Action::HideProp { display, .. }
                if display.as_deref() == Some("") =>
            {
                tracing::warn!("a prop block has no display chosen");
            }
            Action::ShowProp {
                prop: Some(prop),
                display,
            } => {
                let design = self.database().and_then(|database| {
                    database
                        .designs(DesignKind::Prop)
                        .ok()?
                        .into_iter()
                        .find(|(id, _)| *id == prop)
                        .map(|(_, design)| design)
                });
                match design {
                    Some(design) => self.link.send(Command::ShowProp {
                        prop,
                        design: Box::new(design),
                        display,
                    }),
                    None => tracing::warn!(prop, "a prop to show isn't there"),
                }
            }
            Action::HideProp {
                prop: Some(prop),
                display,
            } => self.link.send(Command::HideProp { prop, display }),
            Action::HideAllProps => self.link.send(Command::HideAllProps),
            Action::Decks(decks) => {
                let target = run::deck_target(&self.presentation.items, self.live.slide, decks);
                if let Some(index) = target {
                    self.follow_live = true;
                    self.link.send(Command::GoToSlide { index });
                }
            }
            Action::SetScreen { display, screen } => match screen {
                _ if display.is_empty() => {
                    tracing::warn!("a screen block has no display chosen");
                }
                None => tracing::warn!("a screen block has no screen chosen"),
                Some(model::ScreenChoice::Default) => self.set_screen_of(&display, None),
                Some(model::ScreenChoice::Screen(screen)) => {
                    self.set_screen_of(&display, Some(screen));
                }
            },
            Action::ClassText { class, .. } | Action::ClassHidden { class, .. }
                if class.is_empty() =>
            {
                tracing::warn!("a class block has no class name");
            }
            // Sent with its macro, for its timers (see `continue_macro`).
            Action::ClassText { .. } | Action::Timer { .. } => {}
            Action::ClassHidden { class, hidden } => {
                self.link.send(Command::SetClassHidden { class, hidden });
            }
            // Volumes (ADR-0081): the two in Settings are kept, as their
            // sliders do; the slide's lasts until another slide goes live.
            Action::Volume { which, percent } => match which {
                run::VolumeOf::Output => self.set_audio_level(true, percent as i32),
                run::VolumeOf::Monitor => self.set_audio_level(false, percent as i32),
                run::VolumeOf::Slide => self.link.send(Command::SetSlideLevel {
                    percent: percent.min(100),
                }),
            },
            Action::Wait(_) | Action::End | Action::StartMacro { .. } => {}
        }
    }

    /// Once every stack of run `run` is done it ends: a run from a pinned
    /// button stays lit until it has been lit long enough to see. A run
    /// that was waited for lets its waiting stack carry on.
    fn finish_macro_if_done(&mut self, run: u64) {
        let Some(running) = self.macros.running.iter().find(|found| found.run == run) else {
            return;
        };
        if running.stacks.iter().any(|(runner, _)| runner.is_some()) {
            return;
        }
        let lit = running.started.elapsed();
        if running.from_pin && lit < SHORTEST_LIGHT {
            running.linger.start(
                slint::TimerMode::SingleShot,
                SHORTEST_LIGHT - lit,
                move || {
                    crate::with_controller(|controller| controller.stop_macro(run));
                },
            );
            return;
        }
        self.stop_macro(run);
    }

    /// Run `run` is done.
    fn stop_macro(&mut self, run: u64) {
        let Some(index) = self
            .macros
            .running
            .iter()
            .position(|found| found.run == run)
        else {
            return;
        };
        let done = self.macros.running.remove(index);
        self.show_macro_list();
        if let Some((waiting, stack)) = done.notify {
            self.continue_macro(waiting, stack);
        }
    }

    /// Saves the open macro's blocks.
    fn save_canvas(&mut self) {
        let Some(id) = self.macros.selected else {
            return;
        };
        let stacks = self.macros.canvas.to_stacks();
        // One undo step (ADR-0072).
        self.macros.histories.entry(id).or_default().commit(&stacks);
        if let Some(mut found) = self.read_macro(id) {
            found.stacks = stacks;
            self.write_macro(id, &found);
        }
    }

    /// ⌘Z on the Macros tab (ADR-0072): the open macro's blocks go back a
    /// step.
    pub fn macros_undo(&mut self) {
        self.step_macro_history(true);
    }

    /// ⌘⇧Z (or ⌘Y): the open macro's blocks go forward again.
    pub fn macros_redo(&mut self) {
        self.step_macro_history(false);
    }

    fn step_macro_history(&mut self, back: bool) {
        let Some(id) = self.macros.selected else {
            return;
        };
        if !self.macros.canvas.dragging.is_empty() {
            return;
        }
        let current = self.macros.canvas.to_stacks();
        let history = self.macros.histories.entry(id).or_default();
        let stacks = if back {
            history.undo(&current)
        } else {
            history.redo(&current)
        };
        let Some(stacks) = stacks else {
            return;
        };
        let widths = std::mem::take(&mut self.macros.canvas.widths);
        self.macros.canvas = Canvas::from_stacks(&stacks, widths);
        // New block ids: the rows start again.
        self.macros.rows.set_vec(Vec::new());
        self.show_macro_canvas();
        if let Some(mut found) = self.read_macro(id) {
            found.stacks = stacks;
            self.write_macro(id, &found);
        }
    }

    /// `wanted`, or `wanted [1]` (and so on) if a macro has that name.
    fn free_macro_name(&self, wanted: &str) -> String {
        let taken = |name: &str| self.macros.list.iter().any(|entry| entry.name == name);
        if taken(wanted) {
            model::duplicate_title(wanted, taken)
        } else {
            wanted.to_string()
        }
    }

    /// Stores `added` at the end of the list and opens it.
    fn add_macro(&mut self, added: Macro) {
        let Some(database) = self.database() else {
            return;
        };
        match database.add_macro(&added) {
            Ok(id) => {
                self.macros.list.push(Entry {
                    id,
                    name: added.name,
                    symbol: added.symbol,
                    pinned: added.pinned,
                    hotkey: added.hotkey,
                });
                self.open_macro(Some(id));
                self.show_macro_list();
            }
            Err(error) => super::show_error("Couldn't add the macro", &error.to_string()),
        }
    }

    /// Changes macro `id` with `change` (its name, symbol or pin), saves
    /// it, and shows the list again.
    fn change_macro(&mut self, id: MacroId, change: impl FnOnce(&mut Macro)) {
        if let Some(mut found) = self.read_macro(id) {
            change(&mut found);
            self.write_macro(id, &found);
            if let Some(entry) = self.macros.list.iter_mut().find(|entry| entry.id == id) {
                entry.name = found.name;
                entry.symbol = found.symbol;
                entry.pinned = found.pinned;
                entry.hotkey = found.hotkey;
            }
        }
        self.show_macro_list();
    }

    fn read_macro(&self, id: MacroId) -> Option<Macro> {
        let database = self.database()?;
        match database.macros() {
            Ok(macros) => macros
                .into_iter()
                .find(|(found, _)| *found == id)
                .map(|(_, found)| found),
            Err(error) => {
                tracing::warn!(%error, "couldn't read a macro");
                None
            }
        }
    }

    fn write_macro(&self, id: MacroId, saved: &Macro) {
        if let Some(database) = self.database()
            && let Err(error) = database.save_macro(id, saved)
        {
            super::show_error("Couldn't save the macro", &error.to_string());
        }
    }

    /// Shows macro `id` on the canvas (an empty canvas with `None`), and
    /// centers the view on its blocks.
    fn open_macro(&mut self, id: Option<MacroId>) {
        self.macros.selected = id;
        let stacks = id
            .and_then(|id| self.read_macro(id))
            .map(|found| found.stacks)
            .unwrap_or_default();
        // Its undo history starts here the first time it opens.
        if let Some(id) = id {
            self.macros.histories.entry(id).or_insert_with(|| {
                let mut history = super::history::History::default();
                history.reset(stacks.clone());
                history
            });
        }
        let widths = std::mem::take(&mut self.macros.canvas.widths);
        self.macros.canvas = Canvas::from_stacks(&stacks, widths);
        // New block ids: the rows start again.
        self.macros.rows.set_vec(Vec::new());
        self.show_macro_canvas();
        if let Some(ui) = self.ui.upgrade() {
            let macros = ui.global::<Macros>();
            macros.set_center_serial(macros.get_center_serial().wrapping_add(1));
        }
    }

    /// Shows the macro list (which one is open), and the pinned macros in
    /// the Show tab.
    fn show_macro_list(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let macros = ui.global::<Macros>();
        // Lit while a run from its pinned button goes.
        let running = |id: MacroId| {
            self.macros
                .running
                .iter()
                .any(|run| run.macro_id == id && run.from_pin)
        };
        let row = |entry: &Entry| MacroEntry {
            name: entry.name.as_str().into(),
            symbol: entry.symbol.index() as i32,
            pinned: entry.pinned,
            running: running(entry.id),
        };
        let entries: Vec<MacroEntry> = self.macros.list.iter().map(row).collect();
        let pinned: Vec<MacroEntry> = self
            .macros
            .list
            .iter()
            .filter(|entry| entry.pinned)
            .map(row)
            .collect();
        let selected = self
            .macros
            .list
            .iter()
            .position(|entry| Some(entry.id) == self.macros.selected)
            .map_or(-1, |index| index as i32);
        macros.set_entries(ModelRc::new(VecModel::from(entries)));
        macros.set_pinned(ModelRc::new(VecModel::from(pinned)));
        macros.set_selected(selected);
        macros.set_has_macro(self.macros.selected.is_some());
        self.show_hotkeys();
    }

    /// Shows the canvas's blocks, where dragged ones would snap on, and
    /// the area the blocks cover (the view pans only over it).
    pub(super) fn show_macro_canvas(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let macros_list = &self.macros.list;
        let props = &self.macros.props;
        let screens = &self.macros.screens;
        let name_of = |choice: Choice, chosen: i64| -> String {
            match choice {
                Choice::Macro => macros_list
                    .iter()
                    .find(|entry| entry.id == chosen)
                    .map(|entry| entry.name.clone()),
                Choice::Prop => props
                    .iter()
                    .find(|(prop, _)| *prop == chosen)
                    .map(|(_, name)| name.clone()),
                Choice::Screen => screens
                    .iter()
                    .find(|(screen, _)| *screen == chosen)
                    .map(|(_, name)| name.clone()),
            }
            .unwrap_or_else(|| "(deleted)".into())
        };
        let display_name = |label: &str| self.display_name(label);
        let places = self.macros.canvas.places_named(&name_of, &display_name);
        let rows = &self.macros.rows;
        for (id, place) in places.into_iter().enumerate() {
            let row = MacroBlock {
                kind: place.kind,
                x: place.x,
                y: place.y,
                shown: place.shown,
                dragged: place.dragged,
                selected: place.selected,
                value: place.value.as_str().into(),
                value2: place.value2.as_str().into(),
                body_height: place.body_height,
                else_height: place.else_height,
                value_kind: place.value_kind,
                value2_kind: place.value2_kind,
                has_condition: place.condition.is_some(),
                condition_left: place
                    .condition
                    .as_ref()
                    .map(|condition| condition.left.as_str().into())
                    .unwrap_or_default(),
                condition_left_kind: place
                    .condition
                    .as_ref()
                    .map_or(-1, |condition| condition.left_kind),
                condition_right: place
                    .condition
                    .as_ref()
                    .map(|condition| condition.right.as_str().into())
                    .unwrap_or_default(),
                condition_right_kind: place
                    .condition
                    .as_ref()
                    .map_or(-1, |condition| condition.right_kind),
                condition_negated: place
                    .condition
                    .as_ref()
                    .is_some_and(|condition| condition.negated),
                condition_timer: place
                    .condition
                    .as_ref()
                    .map_or(-1, |condition| condition.timer_check),
            };
            if id >= rows.row_count() {
                rows.push(row);
            } else if rows.row_data(id).as_ref() != Some(&row) {
                rows.set_row_data(id, row);
            }
        }
        let macros = ui.global::<Macros>();
        if !self.macros.attached {
            self.macros.attached = true;
            macros.set_blocks(ModelRc::from(self.macros.rows.clone()));
        }
        // A variable or "is" block being dragged: the window shows which
        // place it would go into (ADR-0071).
        match self.macros.canvas.dragged_value() {
            Some((kind, x, y)) => {
                macros.set_drag_kind(kind);
                macros.set_drag_x(x);
                macros.set_drag_y(y);
            }
            None => macros.set_drag_kind(-1),
        }
        match self.macros.canvas.ghost() {
            Some((kind, x, y)) => {
                macros.set_ghost_kind(kind);
                macros.set_ghost_x(x);
                macros.set_ghost_y(y);
                macros.set_ghost_shown(true);
            }
            None => macros.set_ghost_shown(false),
        }
        let bounds = self.macros.canvas.bounds();
        let (left, top, right, bottom) = bounds.unwrap_or_default();
        let changed = macros.get_has_content() != bounds.is_some()
            || (macros.get_content_left(), macros.get_content_top()) != (left, top)
            || (macros.get_content_right(), macros.get_content_bottom()) != (right, bottom);
        if changed {
            macros.set_has_content(bounds.is_some());
            macros.set_content_left(left);
            macros.set_content_top(top);
            macros.set_content_right(right);
            macros.set_content_bottom(bottom);
            macros.set_content_serial(macros.get_content_serial().wrapping_add(1));
        }
    }
}
