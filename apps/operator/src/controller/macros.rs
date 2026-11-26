//! The Macros tab (Phase 11, ADR-0064, ADR-0065): the macro list and the
//! block canvas.
//!
//! Macros are made of blocks snapped together, as in Scratch: blocks are
//! dragged from the palette onto a grid, moved, snapped into stacks and
//! pulled apart, and dropped back on the palette to delete them. The
//! blocks are samples that only look like what they will do: nothing runs
//! yet. Each macro is kept in the library database with its blocks, saved
//! whenever a drag ends.
//!
//! Positions are in canvas units (the grid's, before zooming). A stack is
//! a column of blocks: each block's top sits on the one above. Dragging a
//! block takes it and every block under it, as in Scratch.

use super::Controller;
use super::library::Pending;
use crate::ui::{MacroBlock, MacroEntry, Macros};
use database::MacroId;
use model::{Block, BlockStack, Macro, MacroSymbol};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The sample blocks (the window names and colors them the same way).
/// "When this macro runs" starts a macro: a hat block, always on top.
pub(super) const WHEN_MACRO_RUNS: i32 = 0;

/// A block's height, without the tab under it.
const BLOCK_HEIGHT: f32 = 48.0;
/// A hat block's height, its dome included.
const HAT_HEIGHT: f32 = 64.0;
/// How close (in canvas units) a dragged stack has to come to snap on.
const SNAP_DISTANCE: f32 = 32.0;
/// About how wide a block is, for the area the view may pan over (the
/// window sizes blocks to their words).
const BLOCK_WIDTH: f32 = 200.0;
/// How far (canvas units) pasted blocks go from the copied ones.
const PASTE_OFFSET: f32 = 24.0;
/// A new macro's name.
const NEW_NAME: &str = "Untitled Macro";

/// The number the window uses for `block` (its place in [`Block::ALL`]).
fn kind_of(block: Block) -> i32 {
    Block::ALL
        .iter()
        .position(|known| *known == block)
        .map_or(0, |index| index as i32)
}

/// The block the window's number `kind` stands for.
fn block_of(kind: i32) -> Block {
    usize::try_from(kind)
        .ok()
        .and_then(|index| Block::ALL.get(index).copied())
        .unwrap_or(Block::WhenMacroRuns)
}

fn is_hat(kind: i32) -> bool {
    kind == WHEN_MACRO_RUNS
}

fn height(kind: i32) -> f32 {
    if is_hat(kind) {
        HAT_HEIGHT
    } else {
        BLOCK_HEIGHT
    }
}

/// A column of blocks (block ids), its top-left corner at `x`, `y`.
#[derive(Debug, Clone, PartialEq)]
struct Stack {
    x: f32,
    y: f32,
    blocks: Vec<usize>,
}

/// Where a dragged stack would snap on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Snap {
    /// Under block `position` of stack `stack` (the blocks under it move
    /// down below the dropped ones).
    After { stack: usize, position: usize },
    /// On top of stack `stack`.
    Before { stack: usize },
}

/// The blocks on the canvas.
#[derive(Debug, Default)]
pub(super) struct Canvas {
    /// Each block's kind, by id. Ids are never reused: a deleted block
    /// keeps its place, so the window's rows stay put while dragging.
    kinds: Vec<i32>,
    deleted: Vec<bool>,
    stacks: Vec<Stack>,
    /// The stacks being dragged. The first is the one grabbed: it snaps;
    /// the others (the rest of the selection) keep their places beside it.
    dragging: Vec<Stack>,
    /// How far the grabbed block is below the top of the grabbed stack.
    grab_offset: f32,
    snap: Option<Snap>,
    /// The selected blocks (ids).
    selected: Vec<usize>,
    /// Each kind's width, as the window draws it (sized to its words);
    /// [`BLOCK_WIDTH`] until the window says.
    widths: Vec<f32>,
}

/// Copied blocks: each stack's selected blocks, as a column at its
/// top-left corner.
pub(super) type CopiedBlocks = Vec<(f32, f32, Vec<i32>)>;

/// Where a block is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub kind: i32,
    pub x: f32,
    pub y: f32,
    pub shown: bool,
    pub dragged: bool,
    pub selected: bool,
}

impl Canvas {
    /// A canvas showing `stacks` (a macro's blocks), with the block widths
    /// the window measured (`widths`).
    fn from_stacks(stacks: &[BlockStack], widths: Vec<f32>) -> Self {
        let mut canvas = Self {
            widths,
            ..Self::default()
        };
        for stack in stacks {
            let blocks = stack
                .blocks
                .iter()
                .map(|block| canvas.add(kind_of(*block)))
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
    fn to_stacks(&self) -> Vec<BlockStack> {
        self.stacks
            .iter()
            .map(|stack| BlockStack {
                x: stack.x.round() as i32,
                y: stack.y.round() as i32,
                blocks: stack
                    .blocks
                    .iter()
                    .map(|id| block_of(self.kinds[*id]))
                    .collect(),
            })
            .collect()
    }

    /// A new block of `kind`, on no stack yet. Returns its id.
    fn add(&mut self, kind: i32) -> usize {
        self.kinds.push(kind);
        self.deleted.push(false);
        self.kinds.len() - 1
    }

    /// How wide a block of `kind` is drawn.
    fn width(&self, kind: i32) -> f32 {
        usize::try_from(kind)
            .ok()
            .and_then(|index| self.widths.get(index).copied())
            .filter(|width| *width > 0.0)
            .unwrap_or(BLOCK_WIDTH)
    }

    /// The area stack `stack` covers (left, top, right, bottom).
    fn stack_box(&self, stack: &Stack) -> (f32, f32, f32, f32) {
        let widest = stack
            .blocks
            .iter()
            .map(|id| self.width(self.kinds[*id]))
            .fold(0.0, f32::max);
        (
            stack.x,
            stack.y,
            stack.x + widest,
            stack.y + self.stack_height(&stack.blocks),
        )
    }

    /// The area the blocks cover (left, top, right, bottom), not counting
    /// the ones being dragged; `None` with no blocks.
    fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.stacks
            .iter()
            .filter(|stack| !stack.blocks.is_empty())
            .map(|stack| self.stack_box(stack))
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    }

    /// A new block of `kind` from the palette, dragged with its top-left
    /// corner at (`x`, `y`), and selected. Returns its id.
    fn start_new(&mut self, kind: i32, x: f32, y: f32) -> usize {
        let id = self.add(kind);
        self.dragging = vec![Stack {
            x,
            y,
            blocks: vec![id],
        }];
        self.grab_offset = 0.0;
        self.selected = vec![id];
        self.snap = self.find_snap();
        id
    }

    /// Block `id` was pressed: with `add` (⌘ or Shift) it joins the
    /// selection or leaves it; otherwise it is selected, unless it already
    /// is (so a selection can be dragged by any of its blocks).
    fn press(&mut self, id: usize, add: bool) {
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

    /// Starts dragging block `id`, with every block under it; if it is
    /// selected, every selected block (and those under them) comes along.
    fn start_drag(&mut self, id: usize) -> bool {
        let Some((home, position)) = self.find(id) else {
            return false;
        };
        if !self.selected.contains(&id) {
            self.selected = vec![id];
        }
        // From each stack, the selected blocks' column from the highest
        // one down; the grabbed stack's column comes first.
        let mut cuts: Vec<(usize, usize)> = Vec::new();
        for (index, stack) in self.stacks.iter().enumerate() {
            let first = stack
                .blocks
                .iter()
                .position(|block| self.selected.contains(block));
            if let Some(first) = first {
                let first = if index == home {
                    first.min(position)
                } else {
                    first
                };
                cuts.push((index, first));
            }
        }
        cuts.sort_by_key(|(index, _)| *index != home);
        let mut chunks = Vec::new();
        for &(index, first) in &cuts {
            let source = &mut self.stacks[index];
            let above: f32 = source.blocks[..first]
                .iter()
                .map(|block| height(self.kinds[*block]))
                .sum();
            let blocks = source.blocks.split_off(first);
            chunks.push(Stack {
                x: source.x,
                y: source.y + above,
                blocks,
            });
        }
        self.grab_offset = chunks
            .first()
            .map(|chunk| {
                let at = chunk
                    .blocks
                    .iter()
                    .position(|block| *block == id)
                    .unwrap_or(0);
                self.stack_height(&chunk.blocks[..at])
            })
            .unwrap_or(0.0);
        self.stacks.retain(|stack| !stack.blocks.is_empty());
        self.dragging = chunks;
        self.snap = self.find_snap();
        true
    }

    /// The grabbed block's top-left corner moved to (`x`, `y`); the other
    /// dragged blocks move with it.
    fn drag_to(&mut self, x: f32, y: f32) {
        let Some(first) = self.dragging.first() else {
            return;
        };
        let (dx, dy) = (x - first.x, y - self.grab_offset - first.y);
        for stack in &mut self.dragging {
            stack.x += dx;
            stack.y += dy;
        }
        self.snap = self.find_snap();
    }

    /// The drag ended: the grabbed blocks snap on where shown (or stay
    /// where they are), and so do the others; or all are deleted (dropped
    /// on the palette, `delete`).
    fn drop(&mut self, delete: bool) {
        let dragged = std::mem::take(&mut self.dragging);
        let snap = self.snap.take();
        if delete {
            for id in dragged.iter().flat_map(|stack| &stack.blocks) {
                self.deleted[*id] = true;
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
            Some(Snap::After { stack, position }) => {
                let target = &mut self.stacks[stack].blocks;
                let rest = target.split_off(position + 1);
                target.extend(grabbed.blocks);
                target.extend(rest);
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

    /// Selects the blocks the box from (`x1`, `y1`) to (`x2`, `y2`)
    /// touches; with `add`, as well as the ones already selected.
    fn select_in(&mut self, (x1, y1): (f32, f32), (x2, y2): (f32, f32), add: bool) {
        let (left, right) = (x1.min(x2), x1.max(x2));
        let (top, bottom) = (y1.min(y2), y1.max(y2));
        if !add {
            self.selected.clear();
        }
        for stack in &self.stacks {
            let mut y = stack.y;
            for &id in &stack.blocks {
                let block_height = height(self.kinds[id]);
                let touches = stack.x <= right
                    && stack.x + self.width(self.kinds[id]) >= left
                    && y <= bottom
                    && y + block_height >= top;
                if touches && !self.selected.contains(&id) {
                    self.selected.push(id);
                }
                y += block_height;
            }
        }
    }

    /// Deletes the selected blocks: the blocks under one close the gap,
    /// as in Scratch. Returns whether any were.
    fn delete_selected(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        for id in std::mem::take(&mut self.selected) {
            self.deleted[id] = true;
        }
        for stack in &mut self.stacks {
            stack.blocks.retain(|id| !self.deleted[*id]);
        }
        self.stacks.retain(|stack| !stack.blocks.is_empty());
        true
    }

    /// The selected blocks, to paste later: each stack's selected blocks,
    /// in order, as a column where the first of them is.
    fn copy_selected(&self) -> CopiedBlocks {
        let mut copied = Vec::new();
        for stack in &self.stacks {
            let mut y = stack.y;
            let mut column: Option<(f32, Vec<i32>)> = None;
            for &id in &stack.blocks {
                if self.selected.contains(&id) {
                    column.get_or_insert((y, Vec::new())).1.push(self.kinds[id]);
                }
                y += height(self.kinds[id]);
            }
            if let Some((top, kinds)) = column {
                copied.push((stack.x, top, kinds));
            }
        }
        copied
    }

    /// Puts copies of `copied` on the canvas, `offset` canvas units right
    /// of and below where they were, and selects them.
    fn paste(&mut self, copied: &CopiedBlocks, offset: f32) {
        self.selected.clear();
        for (x, y, kinds) in copied {
            let blocks: Vec<usize> = kinds.iter().map(|kind| self.add(*kind)).collect();
            self.selected.extend(&blocks);
            self.stacks.push(Stack {
                x: x + offset,
                y: y + offset,
                blocks,
            });
        }
    }

    /// Where the grabbed blocks would snap on, as their first block drawn
    /// there: its kind and top-left corner.
    fn ghost(&self) -> Option<(i32, f32, f32)> {
        let grabbed = self.dragging.first()?;
        let first = self.kinds[*grabbed.blocks.first()?];
        let (x, y) = match self.snap? {
            Snap::After { stack, position } => {
                let target = &self.stacks[stack];
                (
                    target.x,
                    target.y + self.stack_height(&target.blocks[..=position]),
                )
            }
            Snap::Before { stack } => {
                let target = &self.stacks[stack];
                (target.x, target.y - self.stack_height(&grabbed.blocks))
            }
        };
        Some((first, x, y))
    }

    /// Where every block is drawn, by id.
    fn places(&self) -> Vec<Place> {
        let mut places: Vec<Place> = self
            .kinds
            .iter()
            .map(|&kind| Place {
                kind,
                x: 0.0,
                y: 0.0,
                shown: false,
                dragged: false,
                selected: false,
            })
            .collect();
        let stacks = self
            .stacks
            .iter()
            .map(|stack| (stack, false))
            .chain(self.dragging.iter().map(|stack| (stack, true)));
        for (stack, dragged) in stacks {
            let mut y = stack.y;
            for &id in &stack.blocks {
                places[id] = Place {
                    kind: self.kinds[id],
                    x: stack.x,
                    y,
                    shown: !self.deleted[id],
                    dragged,
                    selected: self.selected.contains(&id),
                };
                y += height(self.kinds[id]);
            }
        }
        places
    }

    fn find(&self, id: usize) -> Option<(usize, usize)> {
        self.stacks.iter().enumerate().find_map(|(stack, found)| {
            found
                .blocks
                .iter()
                .position(|block| *block == id)
                .map(|position| (stack, position))
        })
    }

    fn stack_height(&self, blocks: &[usize]) -> f32 {
        blocks.iter().map(|block| height(self.kinds[*block])).sum()
    }

    /// The nearest place the grabbed blocks can snap on: under any block
    /// (unless they start with a hat block), or on top of a stack (unless
    /// it starts with one).
    fn find_snap(&self) -> Option<Snap> {
        let grabbed = self.dragging.first()?;
        let first = self.kinds[*grabbed.blocks.first()?];
        let dragged_height = self.stack_height(&grabbed.blocks);
        let distance = |x: f32, y: f32| ((grabbed.x - x).powi(2) + (grabbed.y - y).powi(2)).sqrt();
        let mut best: Option<(f32, Snap)> = None;
        let mut consider = |gap: f32, snap: Snap| {
            if gap <= SNAP_DISTANCE && best.is_none_or(|(nearest, _)| gap < nearest) {
                best = Some((gap, snap));
            }
        };
        for (index, stack) in self.stacks.iter().enumerate() {
            if !is_hat(first) {
                let mut bottom = stack.y;
                for (position, &block) in stack.blocks.iter().enumerate() {
                    bottom += height(self.kinds[block]);
                    consider(
                        distance(stack.x, bottom),
                        Snap::After {
                            stack: index,
                            position,
                        },
                    );
                }
            }
            if stack
                .blocks
                .first()
                .is_some_and(|top| !is_hat(self.kinds[*top]))
            {
                consider(
                    distance(stack.x, stack.y - dragged_height),
                    Snap::Before { stack: index },
                );
            }
        }
        best.map(|(_, snap)| snap)
    }
}

/// A macro as the list shows it.
#[derive(Debug, Clone)]
struct Entry {
    id: MacroId,
    name: String,
    symbol: MacroSymbol,
    pinned: bool,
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
    }

    /// The Macros tab opened: the first macro opens the first time.
    pub fn macros_shown(&mut self) {
        if !self.macros.opened {
            self.macros.opened = true;
            let first = self.macros.list.first().map(|entry| entry.id);
            self.open_macro(first);
        }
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

    /// Saves the open macro's blocks.
    fn save_canvas(&self) {
        if let Some(id) = self.macros.selected
            && let Some(mut found) = self.read_macro(id)
        {
            found.stacks = self.macros.canvas.to_stacks();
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
        let row = |entry: &Entry| MacroEntry {
            name: entry.name.as_str().into(),
            symbol: entry.symbol.index() as i32,
            pinned: entry.pinned,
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
    }

    /// Shows the canvas's blocks, where dragged ones would snap on, and
    /// the area the blocks cover (the view pans only over it).
    fn show_macro_canvas(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows = &self.macros.rows;
        for (id, place) in self.macros.canvas.places().into_iter().enumerate() {
            let row = MacroBlock {
                kind: place.kind,
                x: place.x,
                y: place.y,
                shown: place.shown,
                dragged: place.dragged,
                selected: place.selected,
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

#[cfg(test)]
mod tests {
    use super::*;

    const NEXT_SLIDE: i32 = 1;
    const CLEAR: i32 = 3;

    /// A canvas with one stack: "when this macro runs", then "next slide",
    /// at (100, 100).
    fn canvas() -> Canvas {
        let mut canvas = Canvas::default();
        canvas.start_new(WHEN_MACRO_RUNS, 100.0, 100.0);
        canvas.drop(false);
        canvas.start_new(NEXT_SLIDE, 103.0, 166.0);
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
        // Pull "next slide" (and "clear" under it) away.
        assert!(canvas.start_drag(1));
        canvas.drag_to(600.0, 600.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0]);
        assert_eq!(canvas.stacks[1].blocks, vec![1, 2]);
        assert_eq!((canvas.stacks[1].x, canvas.stacks[1].y), (600.0, 600.0));
    }

    #[test]
    fn a_block_dropped_into_a_stack_goes_in_between() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 100.0, 212.0);
        canvas.drop(false);
        // A new block under the hat: "next slide" and "clear" move down.
        canvas.start_new(NEXT_SLIDE, 98.0, 166.0);
        assert!(canvas.ghost().is_some(), "where it would go shows");
        canvas.drop(false);
        assert_eq!(canvas.stacks[0].blocks, vec![0, 3, 1, 2]);
    }

    #[test]
    fn hat_blocks_stay_on_top() {
        let mut canvas = canvas();
        // A hat can't go under a block...
        canvas.start_new(WHEN_MACRO_RUNS, 100.0, 212.0);
        assert!(canvas.ghost().is_none());
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 2);
        // ...nor can anything go on top of one.
        canvas.start_new(CLEAR, 100.0, 52.0);
        assert!(canvas.ghost().is_none());
    }

    #[test]
    fn a_block_snaps_on_top_of_a_stack() {
        let mut canvas = Canvas::default();
        canvas.start_new(CLEAR, 300.0, 300.0);
        canvas.drop(false);
        canvas.start_new(NEXT_SLIDE, 302.0, 250.0);
        canvas.drop(false);
        assert_eq!(canvas.stacks.len(), 1);
        assert_eq!(canvas.stacks[0].blocks, vec![1, 0]);
        assert_eq!(canvas.stacks[0].y, 252.0, "the stack grows upward");
    }

    #[test]
    fn a_macros_blocks_come_back_as_saved() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 500.0, 500.0);
        canvas.drop(false);
        let saved = canvas.to_stacks();
        assert_eq!(
            saved[0].blocks,
            vec![Block::WhenMacroRuns, Block::NextSlide]
        );
        assert_eq!(saved[1].blocks, vec![Block::Clear]);
        assert_eq!(Canvas::from_stacks(&saved, Vec::new()).to_stacks(), saved);
        assert_eq!(canvas.bounds(), Some((100.0, 100.0, 700.0, 548.0)));
        assert_eq!(Canvas::default().bounds(), None);
    }

    #[test]
    fn selected_blocks_move_together() {
        let mut canvas = canvas();
        canvas.start_new(CLEAR, 500.0, 500.0);
        canvas.drop(false);
        // Select "next slide" (in the first stack) and "clear".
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
        assert_eq!(
            (places[1].x, places[1].y),
            (200.0, 364.0),
            "the other moved as far"
        );
    }

    #[test]
    fn a_box_selects_the_blocks_it_touches() {
        let mut canvas = canvas();
        canvas.widths = vec![180.0, 100.0];
        // Over "next slide" only (164 to 212 tall, 100 wide).
        canvas.select_in((150.0, 180.0), (190.0, 190.0), false);
        assert_eq!(canvas.selected, vec![1]);
        // Right of it, where only the wider hat reaches: the hat.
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
            vec![(100.0, 100.0, vec![WHEN_MACRO_RUNS, NEXT_SLIDE])]
        );
        canvas.paste(&copied, 24.0);
        assert_eq!(canvas.stacks.len(), 2);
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
}
