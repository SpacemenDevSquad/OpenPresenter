//! Starting and ending typing on a slide.

use crate::controller::Controller;
use model::Element;

impl Controller {
    /// A text box was double-clicked at slide position (`x`, `y`): type
    /// into it, with the word there selected.
    pub fn editor_start_typing(&mut self, index: usize, x: f32, y: f32) {
        // Someone else holds it (ADR-0024).
        if self.element_held(index).is_some() {
            return;
        }
        // A theme's import box shows "Text" placeholders and can't be typed
        // into (ADR-0010).
        if !matches!(
            self.editor_element_mut(index),
            Some(Element::Text(text_box))
                if text_box.import_lines.is_none() && text_box.text_source.is_none()
        ) {
            return;
        }
        self.editor.selected = vec![index];
        self.editor.typing = Some(index);
        self.editor.geometry = None;
        self.show_editor_selection();
        // The caret starts at the end of the text; the drawing that follows
        // brings where the letters are (ADR-0006), and then the word that
        // was double-clicked is selected.
        let end = self.typed_box().map_or(0, |text_box| text_box.text.len());
        self.set_caret(end, end);
        self.double_click_to_type(x, y);
        self.request_editor_image();
    }

    /// The text being typed changed.
    pub fn editor_text_edited(&mut self, index: usize, text: &str) {
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            // Styled parts move with the typed text (ADR-0005).
            let old = text_box.text.clone();
            text_box.set_text(text.to_string());
            self.apply_next_style(index, &old);
            // Typing ends a run of clicks, and any click still waiting for
            // the text to be drawn.
            self.editor.last_press = None;
            self.editor_slide_changed(false);
        }
    }

    /// Typing ended (Esc, or a click elsewhere).
    pub fn editor_stop_typing(&mut self) {
        self.end_typing();
        self.show_editor_selection();
        self.request_editor_image();
    }

    /// Ends typing (saving what was typed), for actions that change the
    /// slide list or undo.
    pub(crate) fn editor_end_typing(&mut self) {
        self.end_typing();
        self.show_editor_selection();
    }

    /// Ends typing, saving what was typed.
    pub(crate) fn end_typing(&mut self) {
        if self.editor.typing.take().is_some() {
            self.editor.geometry = None;
            self.editor.last_press = None;
            self.editor.next_style = None;
            self.show_caret();
            self.editor_slide_changed(true);
        }
    }
}
