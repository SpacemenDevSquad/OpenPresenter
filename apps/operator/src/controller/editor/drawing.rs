//! Drawing the slide being edited.

use crate::controller::Controller;
use crate::controller::show::grid::{THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{self, Drawn, Purpose};
use crate::ui::Editor;
use model::Element;
use slint::{ComponentHandle, Model};

impl Controller {
    /// The editor's slide image was drawn.
    pub(crate) fn editor_drawn(&mut self, serial: u64, drawn: Drawn) {
        if serial != self.editor.serial {
            return;
        }
        self.editor.fitted = drawn.fitted_sizes;
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_image(to_slint_image(&drawn.image));
            editor.set_has_image(true);
        }
        self.drop_sprites_after_drag();
        if let Some((index, geometry)) = drawn.geometry
            && Some(index) == self.editor.typing
        {
            self.editor.geometry = Some(geometry);
            self.show_caret();
            // A press that came before the text was drawn.
            self.select_pressed();
        }
        // The text field types at the fitted size, and with Autosize the
        // size field shows it.
        self.show_editor_elements();
        if self.selected_elements().iter().any(
            |(_, element)| matches!(element, Element::Text(text_box) if text_box.style.autosize),
        ) {
            self.show_editor_toolbar();
        }
    }

    /// Copies the edited slide into the grid and asks for its thumbnail
    /// (and the output preview, if it's live).
    pub(crate) fn update_edited_thumbnail(&mut self) {
        // A prop's or theme's thumbnail is redrawn when it is saved.
        if self.editor.overlays_mode {
            return;
        }
        let Some(index) = self.editor.slide else {
            return;
        };
        let Some(slide) = self.editor_slide().cloned() else {
            return;
        };
        let size = self.editor_slide_size();
        let mut remaining = index;
        for item in &mut self.shown_items {
            if remaining < item.slides.len() {
                item.slides[remaining] = slide.clone();
                break;
            }
            remaining -= item.slides.len();
        }
        // The Reflow tab shows the new text too.
        self.show_reflow();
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
            caret_box: None,
            width: THUMBNAIL_SIZE.0,
            height: THUMBNAIL_SIZE.1,
        });
        if self.viewing.is_none() && self.live.visible_slide() == Some(index) {
            self.show_preview();
        }
    }

    pub(crate) fn request_editor_image(&mut self) {
        let (width, height) = self.editor.canvas;
        if width == 0 || height == 0 {
            return;
        }
        let Some(slide) = self.editor_slide().map(|slide| self.slide_to_draw(slide)) else {
            return;
        };
        self.editor.serial += 1;
        self.previews.request(previews::Job {
            purpose: Purpose::Editor {
                serial: self.editor.serial,
            },
            slide,
            slide_size: self.editor_slide_size(),
            caret_box: self.editor.typing,
            width,
            height,
        });
    }
}
