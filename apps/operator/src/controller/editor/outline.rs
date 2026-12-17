//! Outlines and rounded corners.

use crate::controller::Controller;
use crate::controller::editor::colors::show_color;
use crate::controller::editor::deck_settings::parse_count;
use crate::controller::editor::resizing::has_no_corners;
use crate::controller::editor::text_style::common;
use crate::ui::Editor;
use model::{Element, Outline, StrokeStyle};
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

    /// Shows the background and outline settings of the `selected`
    /// elements, and adds what differs between them to `mixed`.
    pub(crate) fn show_appearance(
        &self,
        editor: &Editor<'_>,
        selected: &[(usize, &Element)],
        mixed: &mut Vec<&str>,
    ) {
        // Circles, triangles, stars and hearts have no corners.
        editor.set_corners_shown(selected.iter().any(|(_, element)| !has_no_corners(element)));
        self.show_lines(selected, mixed);
        let outlines: Vec<Outline> = selected
            .iter()
            .map(|(_, element)| element.outline())
            .collect();
        // Lines have no background.
        let filled: Vec<(usize, &Element)> = selected
            .iter()
            .filter(|(_, element)| !matches!(element, Element::Line(_)))
            .copied()
            .collect();
        let fill = common(filled.iter().map(|(_, element)| element.outline().fill));
        let gradients_differ = self.show_fill_gradient(&filled);
        if !filled.is_empty() && (fill.is_none() || gradients_differ) {
            mixed.push("fill");
        }
        editor.set_fill_mixed(fill.is_none());
        show_color(fill, |color, hex| {
            editor.set_fill_color(color);
            editor.set_fill_hex(hex);
        });
        // Empty shows the field's "Multiple" hint.
        let text = |value: Option<u32>| -> slint::SharedString {
            value
                .map(|value| value.to_string())
                .unwrap_or_default()
                .into()
        };
        let width = common(outlines.iter().map(|outline| outline.stroke_width));
        if width.is_none() {
            mixed.push("outline width");
        }
        editor.set_stroke_width_text(text(width));
        let style = common(outlines.iter().map(|outline| outline.stroke_style));
        if style.is_none() {
            mixed.push("outline style");
        }
        editor.set_stroke_style_index(style.map_or(-1, |style| match style {
            StrokeStyle::Solid => 0,
            StrokeStyle::Dashed => 1,
            StrokeStyle::Dotted => 2,
        }));
        let stroke_color = common(outlines.iter().map(|outline| outline.stroke_color));
        if stroke_color.is_none() {
            mixed.push("outline color");
        }
        editor.set_stroke_color_mixed(stroke_color.is_none());
        show_color(stroke_color, |color, hex| {
            editor.set_stroke_color(color);
            editor.set_stroke_hex(hex);
        });
        // Circles and other drawn shapes have no corners to compare.
        let radius = common(
            selected
                .iter()
                .filter(|(_, element)| !has_no_corners(element))
                .map(|(_, element)| element.outline().corner_radius),
        );
        if radius.is_none() && editor.get_corners_shown() {
            mixed.push("corner radius");
        }
        editor.set_corner_radius_text(text(radius));
    }
}
