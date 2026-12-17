//! Outlines and rounded corners.

use crate::controller::Controller;
use crate::controller::editor::deck_settings::parse_count;
use crate::ui::Editor;
use model::{Outline, StrokeStyle};
use slint::ComponentHandle;

impl Controller {
    /// The outline width field changed.
    pub fn editor_set_stroke_width(&mut self, width: i32) {
        let width = width.clamp(0, 10_000) as u32;
        self.change_outline(|outline| outline.stroke_width = width);
    }

    /// Solid (0), dashed (1) or dotted (2).
    pub fn editor_set_stroke_style(&mut self, style: i32) {
        let style = match style {
            1 => StrokeStyle::Dashed,
            2 => StrokeStyle::Dotted,
            _ => StrokeStyle::Solid,
        };
        self.change_outline(|outline| outline.stroke_style = style);
    }

    /// The corner radius field changed.
    pub fn editor_set_corner_radius(&mut self, radius: i32) {
        let radius = radius.clamp(0, 10_000) as u32;
        self.change_outline(|outline| outline.corner_radius = radius);
    }

    /// The outline width field was left or Enter was pressed in it.
    /// Anything that isn't a width puts the field back.
    pub fn editor_set_stroke_width_text(&mut self, text: &str) {
        match parse_count(text) {
            Some(width) => self.editor_set_stroke_width(width),
            None => self.show_editor_toolbar(),
        }
    }

    /// The outline width field's arrows. Nothing while the widths differ.
    pub fn editor_step_stroke_width(&mut self, step: i32) {
        let width = self
            .ui
            .upgrade()
            .and_then(|ui| parse_count(&ui.global::<Editor>().get_stroke_width_text()));
        if let Some(width) = width {
            self.editor_set_stroke_width((width + step).max(0));
        }
    }

    /// The corner radius field was left or Enter was pressed in it.
    pub fn editor_set_corner_radius_text(&mut self, text: &str) {
        match parse_count(text) {
            Some(radius) => self.editor_set_corner_radius(radius),
            None => self.show_editor_toolbar(),
        }
    }

    /// The corner radius field's arrows. Nothing while the radii differ.
    pub fn editor_step_corner_radius(&mut self, step: i32) {
        let radius = self
            .ui
            .upgrade()
            .and_then(|ui| parse_count(&ui.global::<Editor>().get_corner_radius_text()));
        if let Some(radius) = radius {
            self.editor_set_corner_radius((radius + step).max(0));
        }
    }

    /// Changes the background and outline of every selected element and
    /// saves at once.
    pub(crate) fn change_outline(&mut self, change: impl Fn(&mut Outline)) {
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let mut changed = false;
        for index in selected {
            if let Some(element) = slide.elements.get_mut(index) {
                let mut outline = element.outline();
                change(&mut outline);
                element.set_outline(outline);
                changed = true;
            }
        }
        if changed {
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }
}
