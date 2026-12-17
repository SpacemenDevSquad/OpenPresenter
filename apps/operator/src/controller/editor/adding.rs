//! Adding elements to a slide.

use crate::controller::Controller;
use crate::controller::editor::state::EditorPlace;
use model::{Element, Ellipse, Rectangle, TextBox};

impl Controller {
    /// "+ Add Element": Text Box (0), Rectangle (1), Circle (3), Triangle
    /// (6), Star (7), Heart (8), Line (12) or Live Input (9); Image (2), Video (4) and
    /// Audio (5) ask for a file first. A new text box is ready to type into.
    pub fn editor_add_element(&mut self, kind: i32) {
        self.end_typing();
        if kind == 2 {
            self.editor_add_image();
            return;
        }
        if kind == 4 {
            self.editor_add_video();
            return;
        }
        if kind == 5 {
            self.editor_add_sound();
            return;
        }
        if kind == 9 {
            self.editor_add_live_input();
            return;
        }
        let size = self.editor_slide_size();
        let element = match kind {
            0 => {
                let mut text_box = TextBox::filling(size, "");
                text_box.frame = model::Frame::centered(size, size.width * 3 / 5, size.height / 4);
                Element::Text(text_box)
            }
            1 => Element::Rectangle(Rectangle::new_on(size)),
            3 => Element::Ellipse(Ellipse::new_on(size)),
            6 => Element::Shape(model::Shape::new_on(size, model::ShapeKind::Triangle)),
            7 => Element::Shape(model::Shape::new_on(size, model::ShapeKind::Star)),
            8 => Element::Shape(model::Shape::new_on(size, model::ShapeKind::Heart)),
            12 => Element::Line(model::Line::new_on(size)),
            _ => return,
        };
        let is_text = matches!(element, Element::Text(_));
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor.selected = vec![index];
        self.editor.typing = is_text.then_some(index);
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Where a video being added will go: the slide being edited, in what
    /// is being edited now.
    pub(crate) fn editor_place(&self) -> Option<EditorPlace> {
        Some(EditorPlace {
            overlays: self.editor.overlays_mode,
            source: self.editor.source,
            design: if self.editor.overlays_mode {
                self.design_place()
            } else {
                None
            },
            slide: self.editor.slide?,
        })
    }

    /// Adds copies of `elements` to the editor's slide, moved a little so
    /// they don't hide on top of the originals, and selects them.
    pub(crate) fn paste_elements(&mut self, elements: Vec<Element>) {
        if elements.is_empty() {
            return;
        }
        self.end_typing();
        let theme = self.editing_theme();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        // Only a theme has an import box, and only one (ADR-0010): pasted
        // boxes stop being one unless the theme has none yet.
        let free = theme && !has_import_box(&slide.elements);
        let first = slide.elements.len();
        let copies = elements
            .iter()
            .map(crate::controller::show::slides::clipboard::offset_copy);
        slide.elements.extend(with_one_import_box(copies, free));
        let count = slide.elements.len();
        self.editor.selected = (first..count).collect();
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }
}

/// `elements` with at most one import box: the first, if `free` (pasting
/// into a theme that has none); the others become ordinary text boxes.
fn with_one_import_box(elements: impl Iterator<Item = Element>, mut free: bool) -> Vec<Element> {
    elements
        .map(|mut element| {
            if let Element::Text(text_box) = &mut element
                && text_box.import_lines.is_some()
            {
                if free {
                    free = false;
                } else {
                    text_box.set_import_lines(None);
                }
            }
            element
        })
        .collect()
}

/// True if one of `elements` is a theme's import box.
fn has_import_box(elements: &[Element]) -> bool {
    elements.iter().any(
        |element| matches!(element, Element::Text(text_box) if text_box.import_lines.is_some()),
    )
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/adding.rs"]
mod tests;
