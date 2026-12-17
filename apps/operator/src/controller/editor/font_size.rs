//! The size of text, and Autosize.

use crate::controller::Controller;
use crate::controller::editor::resizing::SizeTarget;
use crate::ui::Editor;
use model::Element;
use slint::ComponentHandle;

impl Controller {
    /// A font size was chosen: for the selected characters while typing
    /// with text selected, otherwise for the whole of every selected box
    /// (every part the same size, like the toolbar's other settings).
    pub fn editor_set_font_size(&mut self, size: i32) {
        let size = size.clamp(1, 10_000) as u32;
        self.change_text(
            |text_box| {
                text_box.style.font_size = size;
                text_box.clear_spans(|span| span.font_size = None);
            },
            |span, _| span.font_size = Some(size),
        );
    }

    /// Typing into the size field began: the size goes to the text
    /// selected now, even if the selection is gone by the time the field
    /// is left (a click on the slide ends typing first).
    pub fn editor_font_size_typing(&mut self) {
        self.editor.size_target = Some(match self.text_selection() {
            Some((index, range)) => SizeTarget::Text(index, range),
            None => SizeTarget::Boxes(self.editor.selected.clone()),
        });
    }

    /// The size field was left or Enter was pressed in it. Anything that
    /// isn't a size puts the field back.
    pub fn editor_set_font_size_text(&mut self, text: &str) {
        let target = self.editor.size_target.take();
        let size = match text.trim().parse::<i32>() {
            Ok(size) if size > 0 => size.clamp(1, 10_000) as u32,
            _ => {
                self.show_editor_toolbar();
                return;
            }
        };
        match target {
            // Selected text when typing began (it may be gone now).
            Some(SizeTarget::Text(index, range)) => {
                if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
                    text_box.style_range(range, |span, _| span.font_size = Some(size));
                    self.editor_slide_changed(true);
                }
                self.show_editor_toolbar();
            }
            // No text was selected: the whole of the boxes selected then.
            Some(SizeTarget::Boxes(indices)) => self.change_text_boxes_at(&indices, |text_box| {
                text_box.style.font_size = size;
                text_box.clear_spans(|span| span.font_size = None);
            }),
            None => self.editor_set_font_size(size as i32),
        }
    }

    /// The size field's − (−1) or + (+1). Nothing while the sizes differ.
    pub fn editor_step_font_size(&mut self, step: i32) {
        let size = self.ui.upgrade().and_then(|ui| {
            ui.global::<Editor>()
                .get_font_size_text()
                .trim()
                .parse::<i32>()
                .ok()
        });
        if let Some(size) = size {
            self.editor_set_font_size((size + step).max(1));
        }
    }

    /// "Autosize" was ticked or unticked. Turning it off keeps the size it
    /// had chosen, so the text doesn't jump.
    pub fn editor_set_autosize(&mut self, on: bool) {
        let fitted = self.editor.fitted.clone();
        let selected = self.editor.selected.clone();
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
                    if text_box.style.autosize
                        && !on
                        && let Some(size) = fitted.get(index).copied().filter(|size| *size > 0)
                    {
                        text_box.style.font_size = size;
                    }
                    text_box.style.autosize = on;
                }
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }

    /// Autosize's Min (`side` 0) or Max (1) field was left or Enter was
    /// pressed in it (ADR-0005). Empty means no limit; anything else that
    /// isn't a size puts the field back.
    pub fn editor_set_autosize_limit_text(&mut self, side: i32, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            self.set_autosize_limit(side, |_, _| None);
            return;
        }
        match text.parse::<u32>() {
            Ok(size) if size > 0 => self.set_autosize_limit(side, |_, _| Some(size)),
            _ => self.show_editor_toolbar(),
        }
    }

    /// The Min or Max field's arrows: from the box's limit, or from the
    /// size it is drawn at when it has none.
    pub fn editor_step_autosize_limit(&mut self, side: i32, step: i32) {
        self.set_autosize_limit(side, |limit, fitted| {
            let from = limit.unwrap_or(fitted).max(1) as i32;
            Some((from + step).max(1) as u32)
        });
    }

    /// Sets every selected text box's Min or Max to `limit(current,
    /// fitted size)`.
    fn set_autosize_limit(&mut self, side: i32, limit: impl Fn(Option<u32>, u32) -> Option<u32>) {
        let fitted = self.editor.fitted.clone();
        let selected = self.editor.selected.clone();
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
                    let size = fitted
                        .get(index)
                        .copied()
                        .unwrap_or(text_box.style.font_size);
                    let style = &mut text_box.style;
                    if side == 0 {
                        style.autosize_min = limit(style.autosize_min, size);
                    } else {
                        style.autosize_max = limit(style.autosize_max, size);
                    }
                }
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }
}
