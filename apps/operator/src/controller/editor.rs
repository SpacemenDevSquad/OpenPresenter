//! The slide editor: the Edit tab (ADR-0009).
//!
//! It edits what the Show grid shows: the presentation, or the library song
//! opened from the library. The slide in the centre is drawn by
//! `slide-render` on the preview thread, so it looks exactly like the
//! projector; the UI draws box outlines, handles and, while typing, a text
//! field on top.
//!
//! Dragging and typing change the slide at once and redraw it, but the
//! change is only *committed* when the drag or the typing ends: then a
//! library song is saved to the database, or the presentation is marked
//! unsaved and sent to the output engine (so a live slide updates).

use super::{Controller, THUMBNAIL_SIZE, show_error, to_slint_image};
use crate::previews::{self, Drawn, Purpose};
use crate::{Editor, EditorBox};
use model::{Rgb, Slide, SlideSize, TextAlignment, TextBox, TextStyle};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

/// The smallest a text box can be resized to, in slide pixels.
const MIN_BOX_SIZE: i32 = 20;

/// The editor's state.
pub(super) struct EditorState {
    /// The slide being edited: its number across what is being edited.
    slide: Option<usize>,
    /// The library song being edited (`None`: the presentation). When this
    /// changes, editing starts again at the first slide.
    source: Option<database::SongId>,
    /// The selected text box.
    selected: Option<usize>,
    /// The text box being typed into.
    typing: Option<usize>,
    /// The size of the slide on screen, in physical pixels.
    canvas: (u32, u32),
    /// Increases with every drawing request; older drawings are ignored.
    serial: u64,
    /// The size each box was last drawn at (shrink to fit), slide pixels.
    fitted: Vec<u32>,
    /// The text boxes shown. Rows are updated in place, so a box being
    /// dragged or typed into isn't rebuilt under the mouse.
    boxes: Rc<VecModel<EditorBox>>,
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
            boxes: Rc::new(VecModel::default()),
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

    /// Gives the UI the editor's box list. Called once at startup, so the
    /// list is attached whenever the Edit tab is first shown.
    pub(super) fn attach_editor(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_boxes(ModelRc::from(self.editor.boxes.clone()));
        }
    }

    fn system_fonts_listed(&mut self, families: Vec<String>) {
        self.editor.system_fonts = Some(families);
        self.editor.loading_fonts = false;
        self.show_editor_boxes();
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

    /// A box was clicked (or -1: the background).
    pub fn editor_select_box(&mut self, index: i32) {
        let count = self
            .editor_slide()
            .map_or(0, |slide| slide.text_boxes.len());
        self.editor.selected = usize::try_from(index).ok().filter(|index| *index < count);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// A box is being dragged to (`x`, `y`).
    pub fn editor_move_box(&mut self, index: usize, x: i32, y: i32) {
        if let Some(text_box) = self.editor_box_mut(index) {
            text_box.x = x;
            text_box.y = y;
            self.editor_slide_changed(false);
        }
    }

    /// A box is being resized by a handle.
    pub fn editor_resize_box(&mut self, index: usize, x: i32, y: i32, width: i32, height: i32) {
        if let Some(text_box) = self.editor_box_mut(index) {
            let (new_x, new_width) = clamp_edge(text_box.x, text_box.width, x, width);
            let (new_y, new_height) = clamp_edge(text_box.y, text_box.height, y, height);
            text_box.x = new_x;
            text_box.width = new_width;
            text_box.y = new_y;
            text_box.height = new_height;
            self.editor_slide_changed(false);
        }
    }

    /// A drag ended.
    pub fn editor_finish_change(&mut self) {
        self.editor_slide_changed(true);
    }

    /// A box was double-clicked: type into it.
    pub fn editor_start_typing(&mut self, index: usize) {
        if self.editor_box_mut(index).is_none() {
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
        if let Some(text_box) = self.editor_box_mut(index) {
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

    /// "+ Text box": adds a box in the middle of the slide and starts
    /// typing into it.
    pub fn editor_insert_box(&mut self) {
        self.end_typing();
        let size = self.shown_slide_size();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let width = size.width * 3 / 5;
        let height = size.height / 4;
        slide.text_boxes.push(TextBox {
            x: ((size.width - width) / 2) as i32,
            y: ((size.height - height) / 2) as i32,
            width,
            height,
            text: String::new(),
            style: TextStyle::default_for(size),
        });
        let index = slide.text_boxes.len() - 1;
        self.editor.selected = Some(index);
        self.editor.typing = Some(index);
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// "Delete text box", or Delete/Backspace with a box selected.
    pub fn editor_delete_box(&mut self) {
        let Some(index) = self.editor.selected else {
            return;
        };
        self.editor.typing = None;
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        if index < slide.text_boxes.len() {
            slide.text_boxes.remove(index);
        }
        self.editor.selected = None;
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Typing in the font search box.
    pub fn editor_search_fonts(&mut self, query: &str) {
        query.trim().clone_into(&mut self.editor.font_query);
        self.show_editor_fonts();
    }

    /// A font was chosen.
    pub fn editor_set_font(&mut self, family: &str) {
        self.change_style(|style| family.clone_into(&mut style.font_family));
    }

    /// The font size field changed.
    pub fn editor_set_font_size(&mut self, size: i32) {
        let size = size.clamp(1, 10_000) as u32;
        self.change_style(|style| style.font_size = size);
    }

    /// "Shrink to fit" was ticked or unticked.
    pub fn editor_set_shrink_to_fit(&mut self, on: bool) {
        self.change_style(|style| style.shrink_to_fit = on);
    }

    /// A weight was chosen (100–900).
    pub fn editor_set_weight(&mut self, weight: i32) {
        let weight = weight.clamp(100, 900) as u16;
        self.change_style(|style| style.weight = weight);
    }

    /// The I button.
    pub fn editor_set_italic(&mut self, on: bool) {
        self.change_style(|style| style.italic = on);
    }

    /// The U button.
    pub fn editor_set_underline(&mut self, on: bool) {
        self.change_style(|style| style.underline = on);
    }

    /// The S button.
    pub fn editor_set_strikethrough(&mut self, on: bool) {
        self.change_style(|style| style.strikethrough = on);
    }

    /// A colour swatch, or a typed `#RRGGBB`. Anything else puts the field
    /// back to the box's colour.
    pub fn editor_set_color(&mut self, hex: &str) {
        match Rgb::from_hex(hex) {
            Some(color) => self.change_style(|style| style.color = color),
            None => self.show_editor_toolbar(),
        }
    }

    /// Left (0), centre (1) or right (2).
    pub fn editor_set_alignment(&mut self, alignment: i32) {
        let alignment = match alignment {
            0 => TextAlignment::Left,
            2 => TextAlignment::Right,
            _ => TextAlignment::Center,
        };
        self.change_style(|style| style.alignment = alignment);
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
        match &mut self.viewing {
            Some((_, song)) => {
                song.slides = song
                    .slides
                    .iter()
                    .map(|slide| slide.scaled(from, size))
                    .collect();
                song.slide_size = size;
            }
            None => {
                for item in &mut self.presentation.items {
                    item.slides = item
                        .slides
                        .iter()
                        .map(|slide| slide.scaled(from, size))
                        .collect();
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
        // The text field types at the fitted size.
        self.show_editor_boxes();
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
        let box_count = self
            .editor_slide()
            .map_or(0, |slide| slide.text_boxes.len());
        self.editor.selected = self.editor.selected.filter(|index| *index < box_count);
        self.editor.typing = self.editor.typing.filter(|index| *index < box_count);

        let size = self.shown_slide_size();
        let title = match &self.viewing {
            Some((_, song)) => format!(
                "Library song: {}. Changes are saved to the library.",
                song.title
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
        self.show_editor_boxes();
        self.show_editor_toolbar();
        self.request_editor_image();
    }

    /// The edited slide changed. Redraws it and, with `commit`, saves the
    /// change and updates its thumbnail.
    fn editor_slide_changed(&mut self, commit: bool) {
        self.show_editor_boxes();
        self.request_editor_image();
        if commit {
            self.save_edits();
            self.update_edited_thumbnail();
        }
    }

    /// Saves what is being edited: a library song to the database; the
    /// presentation is marked unsaved and sent to the output engine.
    fn save_edits(&mut self) {
        match &self.viewing {
            Some((id, song)) => {
                let result = match self.database() {
                    Some(database) => database.save_song_slides(*id, song.slide_size, &song.slides),
                    None => return,
                };
                match result {
                    Ok(()) => self.refresh_songs(),
                    Err(error) => show_error("Couldn't save the song", &error.to_string()),
                }
            }
            None => {
                self.unsaved = true;
                self.send_presentation(true);
                self.show_title();
            }
        }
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

    /// Changes the selected box's style and saves at once.
    fn change_style(&mut self, change: impl FnOnce(&mut TextStyle)) {
        let Some(index) = self.editor.selected else {
            return;
        };
        if let Some(text_box) = self.editor_box_mut(index) {
            change(&mut text_box.style);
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

    /// Updates the box outlines (in place when the count is unchanged).
    fn show_editor_boxes(&self) {
        let rows: Vec<EditorBox> = self
            .editor_slide()
            .map(|slide| {
                slide
                    .text_boxes
                    .iter()
                    .enumerate()
                    .map(|(index, text_box)| {
                        let fitted = self
                            .editor
                            .fitted
                            .get(index)
                            .copied()
                            .unwrap_or(text_box.style.font_size);
                        self.editor_box_row(text_box, fitted)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let model = &self.editor.boxes;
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

    fn editor_box_row(&self, text_box: &TextBox, fitted_size: u32) -> EditorBox {
        let style = &text_box.style;
        let family = if self.font_installed(&style.font_family) {
            style.font_family.clone()
        } else {
            slide_render::DEFAULT_FAMILY.to_string()
        };
        EditorBox {
            x: text_box.x,
            y: text_box.y,
            width: text_box.width as i32,
            height: text_box.height as i32,
            text: text_box.text.clone().into(),
            font_family: family.into(),
            font_size: fitted_size as i32,
            weight: i32::from(style.weight),
            italic: style.italic,
            color: slint::Color::from_rgb_u8(style.color.red, style.color.green, style.color.blue),
            alignment: alignment_index(style.alignment),
        }
    }

    /// Shows the selected box's style in the toolbar.
    fn show_editor_toolbar(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let selected = self
            .editor
            .selected
            .and_then(|index| self.editor_slide()?.text_boxes.get(index));
        if let Some(text_box) = selected {
            let style = &text_box.style;
            editor.set_font_family(style.font_family.clone().into());
            editor.set_font_missing(!self.font_installed(&style.font_family));
            editor.set_font_size(style.font_size as i32);
            editor.set_shrink_to_fit(style.shrink_to_fit);
            editor.set_weight_index((i32::from(style.weight) / 100 - 1).clamp(0, 8));
            editor.set_italic(style.italic);
            editor.set_underline(style.underline);
            editor.set_strikethrough(style.strikethrough);
            editor.set_color_hex(style.color.to_hex().into());
            editor.set_alignment(alignment_index(style.alignment));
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

    /// The slide being edited.
    fn editor_slide(&self) -> Option<&Slide> {
        let index = self.editor.slide?;
        match &self.viewing {
            Some((_, song)) => song.slides.get(index),
            None => self.presentation.slides().nth(index),
        }
    }

    fn editor_slide_mut(&mut self) -> Option<&mut Slide> {
        let index = self.editor.slide?;
        match &mut self.viewing {
            Some((_, song)) => song.slides.get_mut(index),
            None => self
                .presentation
                .items
                .iter_mut()
                .flat_map(|item| item.slides.iter_mut())
                .nth(index),
        }
    }

    fn editor_box_mut(&mut self, index: usize) -> Option<&mut TextBox> {
        self.editor_slide_mut()?.text_boxes.get_mut(index)
    }
}

/// One edge pair of a box being resized: the new start and length, kept at
/// least [`MIN_BOX_SIZE`]. When the start edge was dragged, the far edge
/// stays where it was.
fn clamp_edge(old_start: i32, old_length: u32, start: i32, length: i32) -> (i32, u32) {
    if length >= MIN_BOX_SIZE {
        return (start, length as u32);
    }
    let start = if start == old_start {
        start
    } else {
        old_start + old_length as i32 - MIN_BOX_SIZE
    };
    (start, MIN_BOX_SIZE as u32)
}

fn alignment_index(alignment: TextAlignment) -> i32 {
    match alignment {
        TextAlignment::Left => 0,
        TextAlignment::Center => 1,
        TextAlignment::Right => 2,
    }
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
    }
}
