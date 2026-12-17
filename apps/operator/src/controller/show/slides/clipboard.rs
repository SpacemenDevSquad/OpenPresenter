//! Cut, Copy, Paste and Duplicate, for slides and elements.

use crate::controller::Controller;
use model::{Element, Slide, SlideSize};

/// What was copied.
#[derive(Debug, Clone)]
pub(crate) enum Clipboard {
    /// Whole slides, in order, each with the size it was made for (its
    /// deck's).
    Slides(Vec<(Slide, SlideSize)>),
    /// Elements of a slide, back to front.
    Elements(Vec<Element>),
}

/// How far a pasted or duplicated element is moved from the original, so
/// it doesn't hide exactly on top of it.
pub(crate) const PASTE_OFFSET: i32 = 40;

impl Controller {
    /// ⌘C in the Show tab: copies the selected slides.
    pub fn show_copy(&mut self) {
        let selection = self.slide_selection.clone();
        self.copy_slides(&selection);
    }

    /// ⌘V in the Show tab: pastes after the last selected slide, or after
    /// the last clicked one, or at the end of the first deck.
    pub fn show_paste(&mut self) {
        let after = self
            .slide_selection
            .last()
            .copied()
            .or(self.selection_anchor);
        self.paste_slides_after(after);
    }

    /// ⌘D in the Show tab: duplicates the selected slides.
    pub fn show_duplicate(&mut self) {
        let selection = self.slide_selection.clone();
        self.duplicate_slides(&selection);
    }

    /// ⌘X in the Show tab: copies the selected slides, then deletes them.
    pub fn show_cut(&mut self) {
        self.show_copy();
        self.show_delete();
    }

    /// The Edit menu: 0 undo, 1 redo, 2 cut, 3 copy, 4 paste, 5 duplicate,
    /// 6 delete, on the open tab (`tab`: 0 Show, 1 Edit; Settings has
    /// nothing to cut or paste).
    pub fn edit_command(&mut self, tab: i32, command: i32) {
        /// The Macros tab's number (ADR-0014).
        const MACROS_TAB: i32 = 4;
        match (command, tab) {
            // The Macros tab undoes the open macro's blocks (ADR-0014), not
            // the playlist out of sight.
            (0, MACROS_TAB) => self.macros_undo(),
            (1, MACROS_TAB) => self.macros_redo(),
            (0, _) => self.undo(),
            (1, _) => self.redo(),
            (2, MACROS_TAB) => self.macros_cut_blocks(),
            (3, MACROS_TAB) => self.macros_copy_blocks(),
            (4, MACROS_TAB) => self.macros_paste_blocks(),
            (5, MACROS_TAB) => self.macros_duplicate_blocks(),
            (6, MACROS_TAB) => self.macros_delete_blocks(),
            (2, 0) => self.show_cut(),
            (3, 0) => self.show_copy(),
            (4, 0) => self.show_paste(),
            (5, 0) => self.show_duplicate(),
            (6, 0) => self.show_delete(),
            // The Edit and Overlays tabs share the editor.
            (2, 1 | 2) => self.editor_cut(),
            (3, 1 | 2) => self.editor_copy(),
            (4, 1 | 2) => self.editor_paste(),
            (5, 1 | 2) => self.editor_duplicate(),
            (6, 1 | 2) => self.editor_delete(),
            _ => {}
        }
    }

    /// Delete in the Show tab: deletes the selected slides.
    pub fn show_delete(&mut self) {
        let selection = self.slide_selection.clone();
        self.delete_slides(&selection);
    }

    /// Duplicates `indices`: the copies go, in order, after the last one.
    pub fn duplicate_slides(&mut self, indices: &[usize]) {
        let slides = self.slides_at(indices);
        if !slides.is_empty() {
            self.insert_slides(indices.iter().max().copied(), slides);
        }
    }

    /// Copies `indices` to the app's clipboard.
    pub fn copy_slides(&mut self, indices: &[usize]) {
        let slides = self.slides_at(indices);
        if !slides.is_empty() {
            self.clipboard = Some(Clipboard::Slides(slides));
        }
    }

    /// Pastes the copied slides after slide `index` (scaled to that deck's
    /// slide size). Does nothing if what was copied is an element.
    pub fn paste_slides_after(&mut self, index: Option<usize>) {
        if let Some(Clipboard::Slides(slides)) = self.clipboard.clone() {
            self.insert_slides(index, slides);
        }
    }

    /// ⌘X in the editor: copies the selected elements (or slide), then
    /// deletes them.
    pub fn editor_cut(&mut self) {
        self.editor_copy();
        // A line is cut whole, also with some of its points selected.
        self.editor.line_points.1.clear();
        self.editor_delete();
    }

    /// ⌘C in the editor: the selected element, or the selected slide when
    /// the slide list was clicked last.
    pub fn editor_copy(&mut self) {
        match self.editor_target() {
            EditorTarget::Elements(elements) => {
                self.clipboard = Some(Clipboard::Elements(elements))
            }
            EditorTarget::Slide(index) => self.copy_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    /// ⌘V in the editor: a copied element goes onto the current slide; a
    /// copied slide goes after the current slide.
    pub fn editor_paste(&mut self) {
        match self.clipboard.clone() {
            Some(Clipboard::Elements(elements)) => self.paste_elements(elements),
            // A prop or theme is one slide: copied slides don't go into it.
            Some(Clipboard::Slides(..)) if self.editing_overlays() => {}
            Some(Clipboard::Slides(..)) => self.paste_slides_after(self.editor_current_slide()),
            None => {}
        }
    }

    /// ⌘D in the editor: duplicates the selected element, or the slide.
    pub fn editor_duplicate(&mut self) {
        match self.editor_target() {
            EditorTarget::Elements(elements) => self.paste_elements(elements),
            EditorTarget::Slide(index) => self.duplicate_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    /// Delete/Backspace in the editor: the selected points of a line, the
    /// selected element, or the slide.
    pub fn editor_delete(&mut self) {
        match self.editor_target() {
            EditorTarget::Elements(_) => {
                if !self.delete_line_points() {
                    self.editor_delete_element();
                }
            }
            EditorTarget::Slide(index) => self.delete_slides(&[index]),
            EditorTarget::Nothing => {}
        }
    }

    fn editor_target(&self) -> EditorTarget {
        let slides_focused = self.ui.upgrade().is_some_and(|ui| {
            slint::ComponentHandle::global::<crate::ui::Editor>(&ui).get_slides_focused()
        });
        let elements = self.editor_selected_elements();
        // A prop or theme is one slide: shortcuts act on its elements only.
        if self.editing_overlays() {
            return if elements.is_empty() {
                EditorTarget::Nothing
            } else {
                EditorTarget::Elements(elements)
            };
        }
        if !slides_focused && !elements.is_empty() {
            return EditorTarget::Elements(elements);
        }
        match self.editor_current_slide() {
            Some(index) => EditorTarget::Slide(index),
            None => EditorTarget::Nothing,
        }
    }
}

/// What an editor shortcut acts on.
enum EditorTarget {
    Elements(Vec<Element>),
    Slide(usize),
    Nothing,
}

/// `element` moved by [`PASTE_OFFSET`] down and right.
pub(crate) fn offset_copy(element: &Element) -> Element {
    let mut copy = element.clone();
    let frame = copy.frame_mut();
    frame.x += PASTE_OFFSET;
    frame.y += PASTE_OFFSET;
    copy
}

#[cfg(test)]
#[path = "../../../../tests/unit/controller/show/slides/clipboard.rs"]
mod tests;
