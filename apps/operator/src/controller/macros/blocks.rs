//! Working with the blocks of the open macro.

use crate::controller::Controller;
use crate::controller::macros::canvas::Canvas;
use crate::controller::macros::canvas::kinds::is_set;
use crate::controller::macros::canvas::values::{Choice, Value};

/// How far (canvas units) pasted blocks go from the copied ones.
pub(crate) const PASTE_OFFSET: f32 = 24.0;

impl Controller {
    /// A block was dragged out of the palette: a new one, dragged with its
    /// top-left corner at (`x`, `y`) on the canvas. Only with a macro open.
    pub fn macros_start_new(&mut self, kind: i32, x: f32, y: f32) {
        if self.macros.selected.is_none() {
            return;
        }
        let id = self.macros.canvas.start_new(kind, x, y);
        let values = self.macros.palette.values(kind);
        self.macros.canvas.set_values(id, values);
        // A new variable (ADR-0014), not one already on the canvas.
        if is_set(kind) {
            self.macros.canvas.give_fresh_name(id);
        }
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
    /// `index` of the displays, macros, props, screens or timers it offers.
    pub fn macros_choose(&mut self, id: usize, slot: usize, index: usize) {
        // A "set" block's first menu chooses its variable's kind
        // (ADR-0014).
        if slot == 0 && self.macros.canvas.variable_name(id).is_some() {
            if let Some(kind) = model::VariableKind::ALL.get(index)
                && self.macros.canvas.set_variable_kind(id, *kind)
            {
                self.show_macro_canvas();
                self.save_canvas();
            }
            return;
        }
        let menu = self.macros.canvas.menu_of(id, slot);
        if let Some(chosen) = self.menu_entry(menu, index)
            && self.macros.canvas.set_choice(id, slot, chosen)
        {
            self.show_macro_canvas();
            self.save_canvas();
        }
    }

    /// The same, in the menu of the palette's block of `kind`: kept for
    /// the blocks dragged out of it.
    pub fn macros_choose_in_palette(&mut self, kind: i32, slot: usize, index: usize) {
        let menu = self.macros.palette.menu_of(kind, slot);
        if let Some(chosen) = self.menu_entry(menu, index)
            && self.macros.palette.choose(kind, slot, chosen)
        {
            self.show_palette_values();
        }
    }

    /// Entry `index` of `menu` (see `Canvas::menu_of`): a display added in
    /// Settings, or a macro, prop, screen ("Default" first) or timer.
    fn menu_entry(&self, menu: Option<Option<Choice>>, index: usize) -> Option<Value> {
        match menu {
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
            Some(Some(Choice::Screen)) => {
                match index.checked_sub(1) {
                    None => Some(Value::Screen(Some(model::ScreenChoice::Default))),
                    Some(index) => self.macros.screens.get(index).map(|(screen, _)| {
                        Value::Screen(Some(model::ScreenChoice::Screen(*screen)))
                    }),
                }
            }
            Some(Some(Choice::Timer)) => self
                .macros
                .timer_names
                .get(index)
                .map(|(timer, _)| Value::Timer(Some(*timer))),
            None => None,
        }
    }

    /// The window reports that the dragged variable or "is" block is over
    /// place `place` of block `id` (`over`), or no longer is (ADR-0014).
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

    /// Saves the open macro's blocks.
    fn save_canvas(&mut self) {
        let Some(id) = self.macros.selected else {
            return;
        };
        let stacks = self.macros.canvas.to_stacks();
        // One undo step (ADR-0014).
        self.macros.histories.entry(id).or_default().commit(&stacks);
        if let Some(mut found) = self.read_macro(id) {
            found.stacks = stacks;
            self.write_macro(id, &found);
        }
    }

    /// ⌘Z on the Macros tab (ADR-0014): the open macro's blocks go back a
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
}
