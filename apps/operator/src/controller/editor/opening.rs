//! Opening the editor on a presentation, a slide or a design.

use crate::controller::Controller;
use crate::ui::Editor;
use slint::{ComponentHandle, ModelRc};

/// The Overlays tab's number in the window's top bar.
pub(crate) const OVERLAYS_TAB: i32 = 2;

impl Controller {
    /// The Edit tab (`overlays` false) or the Overlays tab (true) was opened:
    /// they share the editor. Starts listing fonts and their weights
    /// (once).
    pub fn editor_opened(&mut self, overlays: bool) {
        if overlays != self.editor.overlays_mode {
            self.end_typing();
            self.editor.overlays_mode = overlays;
            self.editor.slide = if overlays {
                self.editor.edit_slide = self.editor.slide;
                None
            } else {
                self.editor.edit_slide.take()
            };
            self.editor.selected.clear();
            self.editor.typing = None;
        }
        if overlays {
            self.designs_opened();
        }
        if self.editor.font_families.is_none() && !self.editor.loading_fonts {
            self.editor.loading_fonts = true;
            let started = std::time::Instant::now();
            let spawned = std::thread::Builder::new()
                .name("system-fonts".into())
                .spawn(move || {
                    let families = slide_render::font_families();
                    // The bundled fonts for the font picker, read from the
                    // shared fonts folder here, off the UI thread (ADR-0002).
                    // The window's own font is there since startup.
                    let window_font = crate::window::fonts::window_font_file();
                    // With the fonts that came inside files (ADR-0002).
                    let added = slide_render::added_fonts_folder()
                        .map(|folder| slide_render::font_files_in(&folder))
                        .unwrap_or_default();
                    let bundled: Vec<Vec<u8>> = slide_render::bundled_font_files()
                        .iter()
                        .chain(&added)
                        .filter(|path| Some(*path) != window_font.as_ref())
                        .filter_map(|path| match std::fs::read(path) {
                            Ok(bytes) => Some(bytes),
                            Err(error) => {
                                tracing::warn!(file = %path.display(), %error, "couldn't read a font");
                                None
                            }
                        })
                        .collect();
                    tracing::debug!(
                        families = families.len(),
                        elapsed_ms = started.elapsed().as_millis() as u64,
                        "listed fonts and their weights"
                    );
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::window::fonts::register(bundled);
                        crate::controller::with_controller(|controller| controller.fonts_listed(families));
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "could not start listing system fonts");
                self.editor.font_families = Some(Vec::new());
                self.editor.loading_fonts = false;
            }
        }
        self.editor_refresh();
    }

    /// Gives the UI the editor's element list. Called once at startup, so
    /// the list is attached whenever the Edit tab is first shown.
    pub(crate) fn attach_editor(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_elements(ModelRc::from(self.editor.elements.clone()));
        }
    }

    /// Another prop or theme is being edited (or none): starts again with nothing
    /// selected.
    pub(crate) fn editor_design_changed(&mut self) {
        if !self.editor.overlays_mode {
            return;
        }
        self.end_typing();
        self.editor.selected.clear();
        self.editor.typing = None;
        self.editor.slide = None;
        self.editor_refresh();
    }

    /// A slide was clicked in the editor's list.
    pub fn editor_select_slide(&mut self, index: usize) {
        if self.editor.overlays_mode {
            return;
        }
        self.end_typing();
        self.editor.slide = Some(index);
        self.editor.selected.clear();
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

    /// What is being edited may have changed (the grid was rebuilt): checks
    /// the slide and selection still exist and shows everything again.
    pub(crate) fn editor_refresh(&mut self) {
        if self.editor.overlays_mode {
            self.editor.slide = self.current_design().map(|_| 0);
            self.editor_show_all(self.design_title());
            return;
        }
        let source = self.viewing.as_ref().map(|(id, _)| *id);
        if source != self.editor.source {
            self.editor.source = source;
            self.editor.slide = None;
            self.editor.selected.clear();
            self.editor.typing = None;
        }
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.editor.slide = match (count, self.editor.slide) {
            (0, _) => None,
            (_, None) => Some(0),
            (_, Some(slide)) => Some(slide.min(count - 1)),
        };
        let title = match &self.viewing {
            Some((_, deck)) => format!(
                "Library deck: {}. Changes are saved to the library.",
                deck.title
            ),
            None => format!("Presentation: {}", self.file_display_name()),
        };
        self.editor_show_all(title);
    }

    /// Checks the selection still exists and shows everything again, with
    /// `title` saying what is being edited.
    fn editor_show_all(&mut self, title: String) {
        let element_count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        self.editor.selected.retain(|index| *index < element_count);
        self.editor.typing = self.editor.typing.filter(|index| *index < element_count);

        let size = self.editor_slide_size();
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_title(title.into());
            editor.set_slide_width(size.width as i32);
            editor.set_slide_height(size.height as i32);
            editor.set_current_slide(self.editor.slide.map_or(-1, |slide| slide as i32));
            if self.editor.slide.is_none() {
                editor.set_has_image(false);
            }
        }
        self.editor.fitted.clear();
        self.show_editor_deck();
        self.show_editor_label();
        self.show_editor_slide_transition();
        self.show_editor_slide_actions();
        self.show_editor_selection();
        self.show_editor_elements();
        self.show_editor_toolbar();
        self.request_editor_image();
    }

    /// Makes slide `index` the editor's slide, without redrawing (the
    /// caller rebuilds the grid, which refreshes the editor).
    pub(crate) fn editor_select_slide_quietly(&mut self, index: Option<usize>) {
        if index.is_some() {
            self.editor.slide = index;
            self.editor.selected.clear();
        }
    }

    /// The editor's slide number.
    pub(crate) fn editor_current_slide(&self) -> Option<usize> {
        self.editor.slide
    }
}
