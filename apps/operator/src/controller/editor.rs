//! The slide editor: the Edit tab (ADR-0009, ADR-0010).
//!
//! It edits what the Show grid shows: the presentation, or the library deck
//! opened from the library. The slide in the centre is drawn by
//! `slide-render` on the preview thread, so it looks exactly like the
//! projector; the UI draws element outlines, handles and, while typing, a
//! text field on top.
//!
//! Dragging and typing change the slide at once and redraw it, but the
//! change is only *committed* when the drag or the typing ends: then a
//! library deck is saved to the database, or the presentation is marked
//! unsaved and sent to the output engine (so a live slide updates).

use super::{Controller, THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{self, Drawn, Purpose};
use crate::{Editor, EditorElement};
use model::{
    Color, Element, Rectangle, Slide, SlideSize, StrokeStyle, TextAlignment, TextBox, TextStyle,
};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The smallest an element can be resized to, in slide pixels.
const MIN_ELEMENT_SIZE: i32 = 20;

/// Which colour of the selected element a colour field sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTarget {
    /// A text box's text.
    Text,
    /// A rectangle's fill.
    Fill,
    /// A rectangle's outline.
    Stroke,
}

impl ColorTarget {
    /// From the UI's number: 0 text, 1 fill, 2 outline.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::Text),
            1 => Some(Self::Fill),
            2 => Some(Self::Stroke),
            _ => None,
        }
    }
}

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

    /// Where the element at `index` of `count` moves to.
    fn target(self, index: usize, count: usize) -> usize {
        let last = count.saturating_sub(1);
        match self {
            Self::ToFront => last,
            Self::Forward => (index + 1).min(last),
            Self::Backward => index.saturating_sub(1),
            Self::ToBack => 0,
        }
    }
}

/// The editor's state.
pub(super) struct EditorState {
    /// The slide being edited: its number across what is being edited.
    slide: Option<usize>,
    /// The library deck being edited (`None`: the presentation). When this
    /// changes, editing starts again at the first slide.
    source: Option<database::DeckId>,
    /// The selected element.
    selected: Option<usize>,
    /// The text box being typed into.
    typing: Option<usize>,
    /// The size of the slide on screen, in physical pixels.
    canvas: (u32, u32),
    /// Increases with every drawing request; older drawings are ignored.
    serial: u64,
    /// The font size each element was last drawn at, slide pixels.
    fitted: Vec<u32>,
    /// The elements shown. Rows are updated in place, so an element being
    /// dragged or typed into isn't rebuilt under the mouse.
    elements: Rc<VecModel<EditorElement>>,
    /// The system's font families, once listed (on a background thread
    /// the first time the Edit tab opens).
    system_fonts: Option<Vec<String>>,
    loading_fonts: bool,
    /// What's typed in the font search box.
    font_query: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            slide: None,
            source: None,
            selected: None,
            typing: None,
            canvas: (0, 0),
            serial: 0,
            fitted: Vec::new(),
            elements: Rc::new(VecModel::default()),
            system_fonts: None,
            loading_fonts: false,
            font_query: String::new(),
        }
    }
}

impl Controller {
    // ---------------------------------------------------------------------
    // From the UI
    // ---------------------------------------------------------------------

    /// The Edit tab was opened. Starts listing system fonts (once).
    pub fn editor_opened(&mut self) {
        if self.editor.system_fonts.is_none() && !self.editor.loading_fonts {
            self.editor.loading_fonts = true;
            let started = std::time::Instant::now();
            let spawned = std::thread::Builder::new()
                .name("system-fonts".into())
                .spawn(move || {
                    let families = slide_render::system_font_families();
                    tracing::debug!(
                        families = families.len(),
                        elapsed_ms = started.elapsed().as_millis() as u64,
                        "listed system fonts"
                    );
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::with_controller(|controller| {
                            controller.system_fonts_listed(families)
                        });
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "could not start listing system fonts");
                self.editor.system_fonts = Some(Vec::new());
                self.editor.loading_fonts = false;
            }
        }
        self.editor_refresh();
    }

    /// Gives the UI the editor's element list. Called once at startup, so
    /// the list is attached whenever the Edit tab is first shown.
    pub(super) fn attach_editor(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_elements(ModelRc::from(self.editor.elements.clone()));
        }
    }

    fn system_fonts_listed(&mut self, families: Vec<String>) {
        self.editor.system_fonts = Some(families);
        self.editor.loading_fonts = false;
        self.show_editor_elements();
        self.show_editor_toolbar();
    }

    /// A slide was clicked in the editor's list.
    pub fn editor_select_slide(&mut self, index: usize) {
        self.end_typing();
        self.editor.slide = Some(index);
        self.editor.selected = None;
        self.editor_refresh();
    }

    /// The slide's size on screen changed (window pixels).
    pub fn editor_canvas_resized(&mut self, width: f32, height: f32) {
        let scale = self
            .ui
            .upgrade()
            .map_or(1.0, |ui| ui.window().scale_factor());
        self.editor.canvas = (
            (width * scale).round().max(0.0) as u32,
            (height * scale).round().max(0.0) as u32,
        );
        self.request_editor_image();
    }

    /// An element was clicked (or -1: the background).
    pub fn editor_select_element(&mut self, index: i32) {
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        self.editor.selected = usize::try_from(index).ok().filter(|index| *index < count);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// An element is being dragged to (`x`, `y`).
    pub fn editor_move_element(&mut self, index: usize, x: i32, y: i32) {
        if let Some(element) = self.editor_element_mut(index) {
            let frame = element.frame_mut();
            frame.x = x;
            frame.y = y;
            self.editor_slide_changed(false);
        }
    }

    /// An element is being resized by a handle.
    pub fn editor_resize_element(&mut self, index: usize, x: i32, y: i32, width: i32, height: i32) {
        if let Some(element) = self.editor_element_mut(index) {
            let frame = element.frame_mut();
            (frame.x, frame.width) = clamp_edge(frame.x, frame.width, x, width);
            (frame.y, frame.height) = clamp_edge(frame.y, frame.height, y, height);
            self.editor_slide_changed(false);
        }
    }

    /// A drag ended.
    pub fn editor_finish_change(&mut self) {
        self.editor_slide_changed(true);
    }

    /// A text box was double-clicked: type into it.
    pub fn editor_start_typing(&mut self, index: usize) {
        if !matches!(self.editor_element_mut(index), Some(Element::Text(_))) {
            return;
        }
        self.editor.selected = Some(index);
        self.editor.typing = Some(index);
        self.show_editor_selection();
        self.show_editor_toolbar();
        // Redraw without that box: the text field shows it instead.
        self.request_editor_image();
    }

    /// The text being typed changed.
    pub fn editor_text_edited(&mut self, index: usize, text: &str) {
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            text.clone_into(&mut text_box.text);
            self.editor_slide_changed(false);
        }
    }

    /// Typing ended (Esc, or a click elsewhere).
    pub fn editor_stop_typing(&mut self) {
        self.end_typing();
        self.show_editor_selection();
        self.request_editor_image();
    }

    /// "+ Add Element" → Text Box (0) or Rectangle (1). A new text box is
    /// ready to type into.
    pub fn editor_add_element(&mut self, kind: i32) {
        self.end_typing();
        let size = self.shown_slide_size();
        let element = match kind {
            0 => {
                let mut text_box = TextBox::filling(size, "");
                text_box.frame = model::Frame::centered(size, size.width * 3 / 5, size.height / 4);
                Element::Text(text_box)
            }
            1 => Element::Rectangle(Rectangle::new_on(size)),
            _ => return,
        };
        let is_text = matches!(element, Element::Text(_));
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor.selected = Some(index);
        self.editor.typing = is_text.then_some(index);
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// "Delete …", or Delete/Backspace with an element selected.
    pub fn editor_delete_element(&mut self) {
        let Some(index) = self.editor.selected else {
            return;
        };
        self.editor.typing = None;
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        if index < slide.elements.len() {
            slide.elements.remove(index);
        }
        self.editor.selected = None;
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// The layer buttons: moves the selected element up or down the order
    /// (later elements are drawn on top).
    pub fn editor_reorder(&mut self, reorder: Reorder) {
        let Some(index) = self.editor.selected else {
            return;
        };
        self.end_typing();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        if index >= slide.elements.len() {
            return;
        }
        let target = reorder.target(index, slide.elements.len());
        if target == index {
            return;
        }
        let element = slide.elements.remove(index);
        slide.elements.insert(target, element);
        self.editor.selected = Some(target);
        // The rows change places: rebuild them.
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
    }

    /// Typing in the font search box.
    pub fn editor_search_fonts(&mut self, query: &str) {
        query.trim().clone_into(&mut self.editor.font_query);
        self.show_editor_fonts();
    }

    /// A font was chosen.
    pub fn editor_set_font(&mut self, family: &str) {
        self.change_text_style(|style| family.clone_into(&mut style.font_family));
    }

    /// The font size field changed.
    pub fn editor_set_font_size(&mut self, size: i32) {
        let size = size.clamp(1, 10_000) as u32;
        self.change_text_style(|style| style.font_size = size);
    }

    /// "Autosize" was ticked or unticked. Turning it off keeps the size it
    /// had chosen, so the text doesn't jump.
    pub fn editor_set_autosize(&mut self, on: bool) {
        let fitted = self
            .editor
            .selected
            .and_then(|index| self.editor.fitted.get(index).copied())
            .filter(|size| *size > 0);
        self.change_text_style(|style| {
            if style.autosize
                && !on
                && let Some(size) = fitted
            {
                style.font_size = size;
            }
            style.autosize = on;
        });
    }

    /// A weight was chosen (100–900).
    pub fn editor_set_weight(&mut self, weight: i32) {
        let weight = weight.clamp(100, 900) as u16;
        self.change_text_style(|style| style.weight = weight);
    }

    /// The I button.
    pub fn editor_set_italic(&mut self, on: bool) {
        self.change_text_style(|style| style.italic = on);
    }

    /// The U button.
    pub fn editor_set_underline(&mut self, on: bool) {
        self.change_text_style(|style| style.underline = on);
    }

    /// The S button.
    pub fn editor_set_strikethrough(&mut self, on: bool) {
        self.change_text_style(|style| style.strikethrough = on);
    }

    /// Left (0), centre (1), right (2) or justify (3).
    pub fn editor_set_alignment(&mut self, alignment: i32) {
        let alignment = match alignment {
            0 => TextAlignment::Left,
            2 => TextAlignment::Right,
            3 => TextAlignment::Justify,
            _ => TextAlignment::Center,
        };
        self.change_text_style(|style| style.alignment = alignment);
    }

    /// A colour picked on the colour wheel.
    pub fn editor_set_color(&mut self, target: ColorTarget, color: slint::Color) {
        let color = Color::rgba(color.red(), color.green(), color.blue(), color.alpha());
        self.apply_color(target, color);
    }

    /// The hex box of a colour field changed. Applied once it is a whole
    /// colour (`#RRGGBB` or `#RRGGBBAA`); anything else waits for more
    /// typing.
    pub fn editor_set_color_hex(&mut self, target: ColorTarget, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.apply_color(target, color);
        }
    }

    fn apply_color(&mut self, target: ColorTarget, color: Color) {
        match target {
            ColorTarget::Text => self.change_text_style(|style| style.color = color),
            ColorTarget::Fill => self.change_rectangle(|rectangle| rectangle.fill = color),
            ColorTarget::Stroke => {
                self.change_rectangle(|rectangle| rectangle.stroke_color = color);
            }
        }
    }

    /// The outline width field changed.
    pub fn editor_set_stroke_width(&mut self, width: i32) {
        let width = width.clamp(0, 10_000) as u32;
        self.change_rectangle(|rectangle| rectangle.stroke_width = width);
    }

    /// Solid (0), dashed (1) or dotted (2).
    pub fn editor_set_stroke_style(&mut self, style: i32) {
        let style = match style {
            1 => StrokeStyle::Dashed,
            2 => StrokeStyle::Dotted,
            _ => StrokeStyle::Solid,
        };
        self.change_rectangle(|rectangle| rectangle.stroke_style = style);
    }

    /// The corner radius field changed.
    pub fn editor_set_corner_radius(&mut self, radius: i32) {
        let radius = radius.clamp(0, 10_000) as u32;
        self.change_rectangle(|rectangle| rectangle.corner_radius = radius);
    }

    /// A slide size was chosen ([`SlideSize::PRESETS`] index). Every slide
    /// of what is being edited is scaled to it.
    pub fn editor_set_slide_size(&mut self, preset: usize) {
        let Some((_, size)) = SlideSize::PRESETS.get(preset).copied() else {
            return;
        };
        self.end_typing();
        let from = self.shown_slide_size();
        if from == size {
            return;
        }
        tracing::info!(
            width = size.width,
            height = size.height,
            "changed the slide size"
        );
        let scale = |slides: &mut Vec<Slide>| {
            *slides = slides
                .iter()
                .map(|slide| slide.scaled(from, size))
                .collect();
        };
        match &mut self.viewing {
            Some((_, deck)) => {
                scale(&mut deck.slides);
                deck.slide_size = size;
            }
            None => {
                for item in &mut self.presentation.items {
                    scale(&mut item.slides);
                }
                self.presentation.slide_size = size;
            }
        }
        self.save_edits();
        // Every thumbnail changes; this also refreshes the editor.
        self.show_grid();
        if self.viewing.is_none() {
            self.show_preview();
        }
    }

    // ---------------------------------------------------------------------
    // Drawing finished
    // ---------------------------------------------------------------------

    /// The editor's slide image was drawn.
    pub(super) fn editor_drawn(&mut self, serial: u64, drawn: Drawn) {
        if serial != self.editor.serial {
            return;
        }
        self.editor.fitted = drawn.fitted_sizes;
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_image(to_slint_image(&drawn.image));
            editor.set_has_image(true);
        }
        // The text field types at the fitted size, and with Autosize the
        // size field shows it.
        self.show_editor_elements();
        if self
            .selected_text_box()
            .is_some_and(|text_box| text_box.style.autosize)
        {
            self.show_editor_toolbar();
        }
    }

    // ---------------------------------------------------------------------
    // Keeping the editor up to date
    // ---------------------------------------------------------------------

    /// What is being edited may have changed (the grid was rebuilt): checks
    /// the slide and selection still exist and shows everything again.
    pub(super) fn editor_refresh(&mut self) {
        let source = self.viewing.as_ref().map(|(id, _)| *id);
        if source != self.editor.source {
            self.editor.source = source;
            self.editor.slide = None;
            self.editor.selected = None;
            self.editor.typing = None;
        }
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.editor.slide = match (count, self.editor.slide) {
            (0, _) => None,
            (_, None) => Some(0),
            (_, Some(slide)) => Some(slide.min(count - 1)),
        };
        let element_count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        self.editor.selected = self.editor.selected.filter(|index| *index < element_count);
        self.editor.typing = self.editor.typing.filter(|index| *index < element_count);

        let size = self.shown_slide_size();
        let title = match &self.viewing {
            Some((_, deck)) => format!(
                "Library deck: {}. Changes are saved to the library.",
                deck.title
            ),
            None => format!("Presentation: {}", self.file_display_name()),
        };
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_title(title.into());
            editor.set_slide_width(size.width as i32);
            editor.set_slide_height(size.height as i32);
            editor.set_current_slide(self.editor.slide.map_or(-1, |slide| slide as i32));
            editor.set_slide_size_index(
                SlideSize::PRESETS
                    .iter()
                    .position(|(_, preset)| *preset == size)
                    .map_or(-1, |index| index as i32),
            );
            if self.editor.slide.is_none() {
                editor.set_has_image(false);
            }
        }
        self.editor.fitted.clear();
        self.show_editor_selection();
        self.show_editor_elements();
        self.show_editor_toolbar();
        self.request_editor_image();
    }

    /// The edited slide changed. Redraws it and, with `commit`, saves the
    /// change and updates its thumbnail.
    fn editor_slide_changed(&mut self, commit: bool) {
        self.show_editor_elements();
        self.request_editor_image();
        if commit {
            self.save_edits();
            self.update_edited_thumbnail();
        }
    }

    /// Saves what is being edited (and records it for undo): a library
    /// deck to the database; the presentation is marked unsaved and sent to
    /// the output engine.
    fn save_edits(&mut self) {
        match &self.viewing {
            Some(_) => self.save_viewed_deck(),
            None => {
                self.mark_presentation_edited();
                self.send_presentation(true);
                self.show_title();
            }
        }
    }

    /// Ends typing (saving what was typed), for actions that change the
    /// slide list or undo.
    pub(super) fn editor_end_typing(&mut self) {
        self.end_typing();
        self.show_editor_selection();
    }

    /// Makes slide `index` the editor's slide, without redrawing (the
    /// caller rebuilds the grid, which refreshes the editor).
    pub(super) fn editor_select_slide_quietly(&mut self, index: Option<usize>) {
        if index.is_some() {
            self.editor.slide = index;
            self.editor.selected = None;
        }
    }

    /// The editor's slide number.
    pub(super) fn editor_current_slide(&self) -> Option<usize> {
        self.editor.slide
    }

    /// The selected element.
    pub(super) fn editor_selected_element(&self) -> Option<&Element> {
        self.editor_slide()?.elements.get(self.editor.selected?)
    }

    /// Adds a copy of `element` to the editor's slide, moved a little so it
    /// doesn't hide on top of the original, and selects it.
    pub(super) fn paste_element(&mut self, element: Element) {
        self.end_typing();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(super::slides::offset_copy(&element));
        self.editor.selected = Some(slide.elements.len() - 1);
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Copies the edited slide into the grid and asks for its thumbnail
    /// (and the output preview, if it's live).
    fn update_edited_thumbnail(&mut self) {
        let Some(index) = self.editor.slide else {
            return;
        };
        let Some(slide) = self.editor_slide().cloned() else {
            return;
        };
        let size = self.shown_slide_size();
        let mut remaining = index;
        for item in &mut self.shown_items {
            if remaining < item.slides.len() {
                item.slides[remaining] = slide.clone();
                break;
            }
            remaining -= item.slides.len();
        }
        if let Some((model, row)) = self.locate(index)
            && let Some(mut data) = model.row_data(row)
        {
            data.text = slide.text().into();
            model.set_row_data(row, data);
        }
        self.previews.request(previews::Job {
            purpose: Purpose::Thumbnail {
                version: self.version,
                index,
            },
            slide,
            slide_size: size,
            hidden_box: None,
            width: THUMBNAIL_SIZE.0,
            height: THUMBNAIL_SIZE.1,
        });
        if self.viewing.is_none() && self.live.visible_slide() == Some(index) {
            self.show_preview();
        }
    }

    fn request_editor_image(&mut self) {
        let (width, height) = self.editor.canvas;
        if width == 0 || height == 0 {
            return;
        }
        let Some(slide) = self.editor_slide().cloned() else {
            return;
        };
        self.editor.serial += 1;
        self.previews.request(previews::Job {
            purpose: Purpose::Editor {
                serial: self.editor.serial,
            },
            slide,
            slide_size: self.shown_slide_size(),
            hidden_box: self.editor.typing,
            width,
            height,
        });
    }

    /// Ends typing, saving what was typed.
    fn end_typing(&mut self) {
        if self.editor.typing.take().is_some() {
            self.editor_slide_changed(true);
        }
    }

    /// Changes the selected text box's style and saves at once.
    fn change_text_style(&mut self, change: impl FnOnce(&mut TextStyle)) {
        let Some(index) = self.editor.selected else {
            return;
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            change(&mut text_box.style);
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }

    /// Changes the selected rectangle and saves at once.
    fn change_rectangle(&mut self, change: impl FnOnce(&mut Rectangle)) {
        let Some(index) = self.editor.selected else {
            return;
        };
        if let Some(Element::Rectangle(rectangle)) = self.editor_element_mut(index) {
            change(rectangle);
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }

    fn show_editor_selection(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_selected(self.editor.selected.map_or(-1, |index| index as i32));
            editor.set_typing(self.editor.typing.map_or(-1, |index| index as i32));
        }
    }

    /// Updates the element outlines (in place when the count is unchanged).
    fn show_editor_elements(&self) {
        let rows: Vec<EditorElement> = self
            .editor_slide()
            .map(|slide| {
                slide
                    .elements
                    .iter()
                    .enumerate()
                    .map(|(index, element)| {
                        self.editor_element_row(element, self.editor.fitted.get(index).copied())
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

    fn editor_element_row(&self, element: &Element, fitted_size: Option<u32>) -> EditorElement {
        let frame = element.frame();
        let mut row = EditorElement {
            kind: match element {
                Element::Text(_) => 0,
                Element::Rectangle(_) => 1,
            },
            x: frame.x,
            y: frame.y,
            width: frame.width as i32,
            height: frame.height as i32,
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
        }
        row
    }

    /// Shows the selected element's settings in the toolbar.
    fn show_editor_toolbar(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let selected = self
            .editor
            .selected
            .and_then(|index| Some((index, self.editor_slide()?.elements.get(index)?)));
        match selected {
            None => editor.set_selected_kind(-1),
            Some((index, Element::Text(text_box))) => {
                let style = &text_box.style;
                editor.set_selected_kind(0);
                editor.set_font_family(style.font_family.clone().into());
                editor.set_font_missing(!self.font_installed(&style.font_family));
                let shown_size = if style.autosize {
                    self.editor
                        .fitted
                        .get(index)
                        .copied()
                        .filter(|size| *size > 0)
                        .unwrap_or(style.font_size)
                } else {
                    style.font_size
                };
                editor.set_font_size(shown_size as i32);
                editor.set_autosize(style.autosize);
                editor.set_weight_index((i32::from(style.weight) / 100 - 1).clamp(0, 8));
                editor.set_italic(style.italic);
                editor.set_underline(style.underline);
                editor.set_strikethrough(style.strikethrough);
                editor.set_alignment(alignment_index(style.alignment));
                editor.set_text_color(to_slint_color(style.color));
                editor.set_text_color_hex(style.color.to_hex().into());
            }
            Some((_, Element::Rectangle(rectangle))) => {
                editor.set_selected_kind(1);
                editor.set_fill_color(to_slint_color(rectangle.fill));
                editor.set_fill_hex(rectangle.fill.to_hex().into());
                editor.set_stroke_width(rectangle.stroke_width as i32);
                editor.set_stroke_style_index(match rectangle.stroke_style {
                    StrokeStyle::Solid => 0,
                    StrokeStyle::Dashed => 1,
                    StrokeStyle::Dotted => 2,
                });
                editor.set_stroke_color(to_slint_color(rectangle.stroke_color));
                editor.set_stroke_hex(rectangle.stroke_color.to_hex().into());
                editor.set_corner_radius(rectangle.corner_radius as i32);
            }
        }
        self.show_editor_fonts();
    }

    /// The font list: bundled families first, then the system's, filtered
    /// by the search box.
    fn show_editor_fonts(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let query = self.editor.font_query.to_lowercase();
        let system = self.editor.system_fonts.as_deref().unwrap_or_default();
        let fonts: Vec<slint::SharedString> = slide_render::BUNDLED_FAMILIES
            .iter()
            .copied()
            .chain(system.iter().map(String::as_str))
            .filter(|family| query.is_empty() || family.to_lowercase().contains(&query))
            .map(Into::into)
            .collect();
        editor.set_fonts(ModelRc::new(VecModel::from(fonts)));
        editor.set_fonts_status(
            if self.editor.loading_fonts {
                "Loading this computer's fonts…"
            } else {
                ""
            }
            .into(),
        );
    }

    /// True if `family` is bundled or installed. Until the system fonts
    /// are listed, every family counts as installed.
    fn font_installed(&self, family: &str) -> bool {
        slide_render::is_bundled(family)
            || self.editor.system_fonts.as_ref().is_none_or(|system| {
                system
                    .iter()
                    .any(|installed| installed.eq_ignore_ascii_case(family))
            })
    }

    /// The family a box is drawn in: its own, or the default if missing.
    fn drawn_family(&self, family: &str) -> String {
        if self.font_installed(family) {
            family.to_string()
        } else {
            slide_render::DEFAULT_FAMILY.to_string()
        }
    }

    /// The slide being edited.
    fn editor_slide(&self) -> Option<&Slide> {
        let index = self.editor.slide?;
        match &self.viewing {
            Some((_, deck)) => deck.slides.get(index),
            None => self.presentation.slides().nth(index),
        }
    }

    fn editor_slide_mut(&mut self) -> Option<&mut Slide> {
        let index = self.editor.slide?;
        match &mut self.viewing {
            Some((_, deck)) => deck.slides.get_mut(index),
            None => self
                .presentation
                .items
                .iter_mut()
                .flat_map(|item| item.slides.iter_mut())
                .nth(index),
        }
    }

    fn editor_element_mut(&mut self, index: usize) -> Option<&mut Element> {
        self.editor_slide_mut()?.elements.get_mut(index)
    }

    fn selected_text_box(&self) -> Option<&TextBox> {
        match self.editor_slide()?.elements.get(self.editor.selected?)? {
            Element::Text(text_box) => Some(text_box),
            Element::Rectangle(_) => None,
        }
    }
}

/// One edge pair of an element being resized: the new start and length,
/// kept at least [`MIN_ELEMENT_SIZE`]. When the start edge was dragged, the
/// far edge stays where it was.
fn clamp_edge(old_start: i32, old_length: u32, start: i32, length: i32) -> (i32, u32) {
    if length >= MIN_ELEMENT_SIZE {
        return (start, length as u32);
    }
    let start = if start == old_start {
        start
    } else {
        old_start + old_length as i32 - MIN_ELEMENT_SIZE
    };
    (start, MIN_ELEMENT_SIZE as u32)
}

fn alignment_index(alignment: TextAlignment) -> i32 {
    match alignment {
        TextAlignment::Left => 0,
        TextAlignment::Center => 1,
        TextAlignment::Right => 2,
        TextAlignment::Justify => 3,
    }
}

/// A model colour as a Slint colour.
pub(super) fn to_slint_color(color: Color) -> slint::Color {
    slint::Color::from_argb_u8(color.alpha, color.red, color.green, color.blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizing_keeps_a_minimum_size() {
        // Plenty of room: taken as is.
        assert_eq!(clamp_edge(100, 200, 100, 300), (100, 300));
        assert_eq!(clamp_edge(100, 200, 50, 250), (50, 250));
        // Dragging the far edge too far: the start stays.
        assert_eq!(clamp_edge(100, 200, 100, 5), (100, 20));
        // Dragging the start edge too far: the far edge (300) stays.
        assert_eq!(clamp_edge(100, 200, 295, 5), (280, 20));
    }

    #[test]
    fn alignment_indexes_match_the_toolbar() {
        assert_eq!(alignment_index(TextAlignment::Left), 0);
        assert_eq!(alignment_index(TextAlignment::Center), 1);
        assert_eq!(alignment_index(TextAlignment::Right), 2);
        assert_eq!(alignment_index(TextAlignment::Justify), 3);
    }

    #[test]
    fn reordering_moves_within_the_list() {
        assert_eq!(Reorder::ToFront.target(1, 4), 3);
        assert_eq!(Reorder::Forward.target(1, 4), 2);
        assert_eq!(Reorder::Forward.target(3, 4), 3);
        assert_eq!(Reorder::Backward.target(1, 4), 0);
        assert_eq!(Reorder::Backward.target(0, 4), 0);
        assert_eq!(Reorder::ToBack.target(2, 4), 0);
        assert_eq!(Reorder::from_index(9), None);
    }

    #[test]
    fn colours_keep_their_opacity_for_the_ui() {
        let color = to_slint_color(Color::rgba(1, 2, 3, 4));
        assert_eq!(
            (color.red(), color.green(), color.blue(), color.alpha()),
            (1, 2, 3, 4)
        );
        assert_eq!(ColorTarget::from_index(2), Some(ColorTarget::Stroke));
        assert_eq!(ColorTarget::from_index(3), None);
    }
}
