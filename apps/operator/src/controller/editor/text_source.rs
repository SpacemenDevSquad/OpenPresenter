//! Text that comes from a slide, a class or an import.

use crate::controller::Controller;
use crate::controller::editor::deck_settings::parse_count;
use model::Element;

impl Controller {
    /// A screen's Config section → Text (ADR-0010): 0 the box's own text,
    /// 1 the current slide's, 2 the previous slide's, 3 the next slide's.
    /// A box showing a slide's text says which in the editor and can't be
    /// typed into.
    pub fn editor_set_text_source(&mut self, choice: i32) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        let source = match choice {
            1 => Some(model::TextSource::CurrentSlide),
            2 => Some(model::TextSource::PreviousSlide),
            3 => Some(model::TextSource::NextSlide),
            _ => None,
        };
        self.end_typing();
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            if text_box.text_source == source {
                return;
            }
            text_box.text_source = source;
            if let Some(source) = source {
                text_box.text = source.placeholder().to_string();
                text_box.spans.clear();
            }
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// A screen's Config section → Class (ADR-0010): the selected element's
    /// class name, for macros. Spaces around it are dropped.
    pub fn editor_set_element_class(&mut self, class: &str) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        let class = class.trim().to_string();
        if let Some(element) = self.editor_element_mut(index)
            && element.class() != class
        {
            element.set_class(class);
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// The Config section's checkbox (ADR-0010): the selected text box
    /// receives imported text, or no longer does. Only one box of a theme
    /// can: turning it on turns it off on the others.
    pub fn editor_set_import_box(&mut self, on: bool) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        self.end_typing();
        let lines = crate::controller::settings::deck_defaults::DEFAULT_LINES_PER_SLIDE as u32;
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for (position, element) in slide.elements.iter_mut().enumerate() {
            if let Element::Text(text_box) = element {
                match (position == index, on) {
                    (true, true) => {
                        let lines = text_box.import_lines.unwrap_or(lines);
                        text_box.set_import_lines(Some(lines));
                    }
                    _ if text_box.import_lines.is_some() => text_box.set_import_lines(None),
                    _ => {}
                }
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }

    /// The Config section's Lines field was left or Enter was pressed in
    /// it. Anything that isn't 1 to 8 puts the field back.
    pub fn editor_set_import_lines_text(&mut self, text: &str) {
        match parse_count(text) {
            Some(lines) => self.set_import_lines(|_| lines),
            None => self.show_editor_toolbar(),
        }
    }

    /// The Lines field's arrows.
    pub fn editor_step_import_lines(&mut self, step: i32) {
        self.set_import_lines(|lines| lines + step);
    }

    pub(crate) fn set_import_lines(&mut self, lines: impl Fn(i32) -> i32) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index)
            && let Some(current) = text_box.import_lines
        {
            let new = lines(current as i32).clamp(
                1,
                crate::controller::settings::deck_defaults::MAX_LINES_PER_SLIDE as i32,
            ) as u32;
            if new != current {
                text_box.set_import_lines(Some(new));
                self.editor_slide_changed(true);
            }
        }
        self.show_editor_toolbar();
    }
}
