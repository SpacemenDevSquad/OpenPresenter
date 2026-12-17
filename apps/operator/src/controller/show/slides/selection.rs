//! Choosing slides on the Show tab.

use crate::controller::Controller;
use crate::ui;
use slint::ComponentHandle;
use slint::Model;

impl Controller {
    /// A slide in the Show grid was clicked. A plain click puts it live
    /// (unless a library deck is open) and clears the selection, so the
    /// live slide is never deleted or moved by accident; it becomes where a
    /// Shift range starts. Shift selects the range from there; ⌘ (Ctrl)
    /// adds or removes one slide. Shift and ⌘ clicks don't go live.
    pub fn slide_clicked(&mut self, index: usize, shift: bool, toggle: bool) {
        let anchor = self.selection_anchor.unwrap_or(index);
        if shift {
            self.slide_selection = (anchor.min(index)..=anchor.max(index)).collect();
        } else if toggle {
            match self
                .slide_selection
                .iter()
                .position(|selected| *selected == index)
            {
                Some(position) => {
                    self.slide_selection.remove(position);
                }
                None => {
                    self.slide_selection.push(index);
                    self.slide_selection.sort_unstable();
                }
            }
            self.selection_anchor = Some(index);
        } else {
            self.slide_selection.clear();
            self.selection_anchor = Some(index);
            // A disabled slide never goes live (ADR-0005).
            if !self.shown_slide_disabled(index) {
                self.go_to(index);
            }
        }
        self.show_slide_selection();
    }

    /// The slides a menu action on slide `index` applies to: the whole
    /// selection if `index` is part of it, otherwise just that slide.
    pub(crate) fn targets(&self, index: usize) -> Vec<usize> {
        if self.slide_selection.contains(&index) {
            self.slide_selection.clone()
        } else {
            vec![index]
        }
    }

    /// Marks the selected slides in the grid.
    pub(crate) fn show_slide_selection(&mut self) {
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.slide_selection.retain(|index| *index < count);
        self.selection_anchor = self.selection_anchor.filter(|index| *index < count);
        for index in 0..count {
            let selected = self.slide_selection.contains(&index);
            if let Some((model, row)) = self.locate(index)
                && let Some(mut data) = model.row_data(row)
                && data.selected != selected
            {
                data.selected = selected;
                model.set_row_data(row, data);
            }
        }
        if let Some(ui) = self.ui.upgrade() {
            // The right-click menu says "Slides" when several are selected.
            ui.global::<ui::Show>().set_selected_slide_count(
                i32::try_from(self.slide_selection.len()).unwrap_or(i32::MAX),
            );
        }
    }

    /// ⌘A in the Show tab: selects every slide shown (the playlist's, or
    /// the open library deck's).
    pub fn show_select_all(&mut self) {
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.slide_selection = (0..count).collect();
        self.show_slide_selection();
    }
}
