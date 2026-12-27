//! Choosing elements.

use crate::controller::Controller;
use crate::ui::Editor;
use model::Slide;
use slint::ComponentHandle;

impl Controller {
    /// An element was clicked without ⌘ or Shift (or -1: the background).
    /// It becomes the only selected element, unless it is already part of
    /// the selection (so dragging it moves them all).
    pub fn editor_select_element(&mut self, index: i32) {
        self.editor.line_points.1.clear();
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        // A hidden element can't be selected (ADR-0005), nor one someone
        // else holds (ADR-0024).
        if usize::try_from(index)
            .is_ok_and(|index| self.element_hidden(index) || self.element_held(index).is_some())
        {
            return;
        }
        match usize::try_from(index).ok().filter(|index| *index < count) {
            Some(index) if self.editor.selected.contains(&index) => {}
            Some(index) => self.editor.selected = vec![index],
            None => self.editor.selected.clear(),
        }
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// ⌘-click or Shift-click on an element: adds it to the selection, or
    /// takes it out.
    pub fn editor_toggle_element(&mut self, index: usize) {
        self.editor.line_points.1.clear();
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        if index >= count || self.element_hidden(index) || self.element_held(index).is_some() {
            return;
        }
        match self
            .editor
            .selected
            .iter()
            .position(|selected| *selected == index)
        {
            Some(position) => {
                self.editor.selected.remove(position);
            }
            None => {
                self.editor.selected.push(index);
                self.editor.selected.sort_unstable();
            }
        }
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// A box was dragged on the slide from (`x1`, `y1`) to (`x2`, `y2`)
    /// (slide pixels): every element it touches is selected (added to the
    /// selection with `add`).
    pub fn editor_select_in_rect(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, add: bool) {
        self.editor.line_points.1.clear();
        let Some(slide) = self.editor_slide() else {
            return;
        };
        let touched: Vec<usize> =
            elements_touching(slide, (x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)))
                .into_iter()
                .filter(|index| self.element_held(*index).is_none())
                .collect();
        if !add {
            self.editor.selected.clear();
        }
        for index in touched {
            if !self.editor.selected.contains(&index) {
                self.editor.selected.push(index);
            }
        }
        self.editor.selected.sort_unstable();
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// ⌘A in the editor (not while typing, where it selects the text):
    /// selects every element on the slide.
    pub fn editor_select_all(&mut self) {
        self.editor.line_points.1.clear();
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        self.editor.selected = (0..count)
            .filter(|index| !self.element_hidden(*index) && self.element_held(*index).is_none())
            .collect();
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    pub(crate) fn show_editor_selection(&self) {
        // The others see what this person holds (ADR-0024).
        self.holding_may_have_changed();
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_selected_count(self.editor.selected.len() as i32);
            editor.set_typing(self.editor.typing.map_or(-1, |index| index as i32));
        }
        self.show_editor_elements();
    }
}

/// The elements of `slide` whose frames touch the box `(left, top, right,
/// bottom)` (slide pixels).
fn elements_touching(
    slide: &Slide,
    (left, top, right, bottom): (i32, i32, i32, i32),
) -> Vec<usize> {
    slide
        .elements
        .iter()
        .enumerate()
        .filter(|(_, element)| !element.hidden())
        .filter(|(_, element)| {
            // A line: where it is, not all of the box around it.
            if let model::Element::Line(line) = element {
                return line.touches((left, top, right, bottom));
            }
            // A turned element: the upright box around it (ADR-0005).
            let frame = element.frame().bounds();
            let (frame_right, frame_bottom) =
                (frame.x + frame.width as i32, frame.y + frame.height as i32);
            frame.x <= right && frame_right >= left && frame.y <= bottom && frame_bottom >= top
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/selection.rs"]
mod tests;
