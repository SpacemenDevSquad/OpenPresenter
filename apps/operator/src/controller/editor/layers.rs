//! The list of elements, and their order on the slide.

use crate::controller::Controller;
use crate::controller::editor::colors::to_slint_color;
use crate::controller::editor::text_style::{alignment_index, vertical_alignment_index};
use crate::ui::EditorElement;
use model::Element;
use slint::Model;

/// A change to the selected element's place in the layer order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reorder {
    /// On top of everything.
    ToFront,
    /// One step up.
    Forward,
    /// One step down.
    Backward,
    /// Behind everything.
    ToBack,
}

impl Reorder {
    /// From the UI's number: 0 to front, 1 forward, 2 backward, 3 to back.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::ToFront),
            1 => Some(Self::Forward),
            2 => Some(Self::Backward),
            3 => Some(Self::ToBack),
            _ => None,
        }
    }
}

/// A text's first line, cut to a few words, for the element list (`None`
/// if it has no text).
fn first_words(text: &str) -> Option<String> {
    const MOST: usize = 40;
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= MOST {
        return Some(line.into());
    }
    let cut: String = line.chars().take(MOST).collect();
    Some(format!("{}…", cut.trim_end()))
}

impl Controller {
    /// "Delete", or Delete/Backspace with elements selected.
    pub fn editor_delete_element(&mut self) {
        if self.editor.selected.is_empty() {
            return;
        }
        self.editor.typing = None;
        let selected = std::mem::take(&mut self.editor.selected);
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for index in selected.into_iter().rev() {
            if index < slide.elements.len() {
                slide.elements.remove(index);
            }
        }
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// The layer buttons: moves the selected elements up or down the order
    /// (later elements are drawn on top), keeping their order among
    /// themselves.
    pub fn editor_reorder(&mut self, reorder: Reorder) {
        if self.editor.selected.is_empty() {
            return;
        }
        self.end_typing();
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let new_selection = reorder_elements(&mut slide.elements, &selected, reorder);
        if new_selection == selected {
            return;
        }
        self.editor.selected = new_selection;
        // The rows change places: rebuild them.
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
    }

    /// Whether element `index` of the edited slide is hidden (ADR-0005).
    pub(crate) fn element_hidden(&self, index: usize) -> bool {
        self.editor_slide()
            .and_then(|slide| slide.elements.get(index))
            .is_some_and(Element::hidden)
    }

    /// The eye of element `index` in the element list was clicked
    /// (ADR-0005): it is hidden (drawn nowhere, never played, and taken out
    /// of the selection) or shown again. Saved, so it can be undone.
    pub fn editor_toggle_hidden(&mut self, index: usize) {
        // Someone else holds it (ADR-0024).
        if self.element_held(index).is_some() {
            return;
        }
        if self.editor.typing == Some(index) {
            self.end_typing();
        }
        let Some(element) = self.editor_element_mut(index) else {
            return;
        };
        let hidden = !element.hidden();
        element.set_hidden(hidden);
        if hidden {
            self.editor.selected.retain(|selected| *selected != index);
        }
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// An element of the list was dragged to another place (ADR-0006):
    /// element `from` goes to `to` (both counted back to front), in front
    /// of or behind the others, and is selected.
    pub fn editor_move_layer(&mut self, from: usize, to: usize) {
        // The moved element is selected, which it can't be while someone
        // else holds it (ADR-0024).
        if self.element_held(from).is_some() {
            return;
        }
        self.end_typing();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        if from >= slide.elements.len() || from == to {
            return;
        }
        let to = to.min(slide.elements.len() - 1);
        let element = slide.elements.remove(from);
        slide.elements.insert(to, element);
        self.editor.selected = vec![to];
        // The rows change places: rebuild them.
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Updates the element outlines (in place when the count is unchanged).
    pub(crate) fn show_editor_elements(&self) {
        self.show_line_points();
        let selected_line = self.selected_line();
        let held: Vec<Option<slint::Color>> =
            (0..self.editor_slide().map_or(0, |slide| slide.elements.len()))
                .map(|index| self.element_held(index))
                .collect();
        let rows: Vec<EditorElement> = self
            .editor_slide()
            .map(|slide| {
                slide
                    .elements
                    .iter()
                    .enumerate()
                    .map(|(index, element)| {
                        let mut row = self
                            .editor_element_row(element, self.editor.fitted.get(index).copied());
                        if let Element::Line(line) = element {
                            let mut lines = self.editor.lines.borrow_mut();
                            let points = match &selected_line {
                                Some((of, _, points)) if *of == index => &points[..],
                                _ => &[],
                            };
                            lines.entry(index).or_default().show(line, points, &mut row);
                            row.color = to_slint_color(line.stroke_color);
                            if self.editor.bending == Some(index) {
                                row.live_shape = slide_render::line_commands(line).into();
                            }
                        }
                        row.selected = self.editor.selected.contains(&index);
                        if let Some(color) = held.get(index).copied().flatten() {
                            row.held = true;
                            row.held_color = color;
                        }
                        if let Some(sprite) = self.editor.sprites.get(&index) {
                            row.sprite = sprite.clone();
                            row.has_sprite = true;
                        }
                        row
                    })
                    .collect()
            })
            .unwrap_or_default();
        let model = &self.editor.elements;
        if model.row_count() == rows.len() {
            for (index, row) in rows.into_iter().enumerate() {
                if model.row_data(index).as_ref() != Some(&row) {
                    model.set_row_data(index, row);
                }
            }
        } else {
            model.set_vec(rows);
        }
    }

    /// What the element list calls `element`: a text box's first words, a
    /// video's or sound's name, otherwise what it is.
    fn element_label(&self, element: &Element) -> String {
        match element {
            Element::Text(text_box) => {
                first_words(&text_box.text).unwrap_or_else(|| "Text Box".into())
            }
            Element::Rectangle(_) => "Rectangle".into(),
            Element::Ellipse(_) => "Circle".into(),
            Element::Shape(shape) => match shape.kind {
                model::ShapeKind::Triangle => "Triangle".into(),
                model::ShapeKind::Star => "Star".into(),
                model::ShapeKind::Heart => "Heart".into(),
            },
            Element::Line(_) => "Line".into(),
            // Pictures keep no file name.
            Element::Image(_) => "Image".into(),
            Element::Video(video) => self.media_label(&video.media, "Video"),
            Element::Audio(audio) => self.media_label(&audio.media, "Audio"),
            Element::LiveInput(live) => live
                .source
                .as_ref()
                .map_or_else(|| "Live Input".into(), |source| source.name.clone()),
        }
    }

    /// A video's or sound's name (its file's, if it has none), or
    /// `fallback` if it isn't known.
    fn media_label(&self, id: &model::MediaId, fallback: &str) -> String {
        if let Some(name) = self.editor.media_names.borrow().get(id) {
            return name.clone();
        }
        let Some(stored) = self
            .database()
            .and_then(|database| database.media(id).ok().flatten())
        else {
            return fallback.into();
        };
        let name = if stored.name.is_empty() {
            stored.file
        } else {
            stored.name
        };
        self.editor
            .media_names
            .borrow_mut()
            .insert(id.clone(), name.clone());
        name
    }

    fn editor_element_row(&self, element: &Element, fitted_size: Option<u32>) -> EditorElement {
        // An icon is always the same size (ADR-0012, ADR-0013).
        let shown = element.shown_frame();
        let frame = &shown;
        let mut row = EditorElement {
            kind: match element {
                Element::Text(_) => 0,
                Element::Rectangle(_) => 1,
                Element::Image(_) => 2,
                Element::Ellipse(_) => 3,
                Element::Shape(shape) => match shape.kind {
                    model::ShapeKind::Triangle => 6,
                    model::ShapeKind::Star => 7,
                    model::ShapeKind::Heart => 8,
                },
                Element::Line(_) => 12,
                Element::Video(_) => 4,
                Element::Audio(_) => 5,
                Element::LiveInput(live) => match live.kind {
                    model::LiveKind::None | model::LiveKind::Video => 9,
                    model::LiveKind::Audio => 10,
                    model::LiveKind::Display => 11,
                },
            },
            x: frame.x,
            y: frame.y,
            width: frame.width as i32,
            height: frame.height as i32,
            rotation: frame.rotation as f32,
            label: self.element_label(element).into(),
            hidden: element.hidden(),
            overhang: element.overhang() as i32,
            ..EditorElement::default()
        };
        if let Element::Text(text_box) = element {
            let style = &text_box.style;
            row.text = text_box.text.clone().into();
            row.font_family = self.drawn_family(&style.font_family).into();
            row.font_size = fitted_size
                .filter(|size| *size > 0)
                .unwrap_or(style.font_size) as i32;
            row.weight = i32::from(style.weight);
            row.italic = style.italic;
            row.color = to_slint_color(style.color);
            row.alignment = alignment_index(style.alignment);
            row.vertical_alignment = vertical_alignment_index(style.vertical_alignment);
        }
        row
    }
}

/// Moves the elements at `selected` (sorted) up or down the order,
/// keeping their order among themselves. Returns their new indexes.
fn reorder_elements(
    elements: &mut Vec<Element>,
    selected: &[usize],
    reorder: Reorder,
) -> Vec<usize> {
    let count = elements.len();
    let selected: Vec<usize> = selected
        .iter()
        .copied()
        .filter(|index| *index < count)
        .collect();
    if selected.is_empty() {
        return selected;
    }
    let moving: Vec<Element> = selected
        .iter()
        .map(|index| elements[*index].clone())
        .collect();
    let mut rest: Vec<Element> = elements
        .iter()
        .enumerate()
        .filter(|(index, _)| !selected.contains(index))
        .map(|(_, element)| element.clone())
        .collect();
    // Where the group goes among the others.
    let insert_at = match reorder {
        Reorder::ToFront => rest.len(),
        Reorder::ToBack => 0,
        // One step: past the next unselected element in that direction.
        Reorder::Forward => {
            let last = *selected.last().unwrap_or(&0);
            let others_before = (0..=last.min(count - 1))
                .filter(|index| !selected.contains(index))
                .count();
            (others_before + 1).min(rest.len())
        }
        Reorder::Backward => {
            let first = selected[0];
            let others_before = (0..first).filter(|index| !selected.contains(index)).count();
            others_before.saturating_sub(1)
        }
    };
    let new_indexes = (insert_at..insert_at + moving.len()).collect();
    rest.splice(insert_at..insert_at, moving);
    *elements = rest;
    new_indexes
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/editor/layers.rs"]
mod tests;
