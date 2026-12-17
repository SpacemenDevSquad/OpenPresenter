//! The sidebar's picture of what a display shows.

use crate::controller::Controller;
use crate::previews::{self, Purpose};
use crate::ui;
use model::Slide;
use protocol::DisplayInfo;
use slint::ComponentHandle;

/// Width of the sidebar's output preview image.
const PREVIEW_WIDTH: u32 = 512;

impl Controller {
    /// The sidebar's ◀ (-1) and ▶ (+1) buttons.
    pub fn cycle_preview(&mut self, step: isize) {
        let with_output: Vec<&DisplayInfo> = self
            .displays
            .iter()
            .filter(|display| display.has_output)
            .collect();
        if with_output.is_empty() {
            return;
        }
        let current = with_output
            .iter()
            .position(|display| Some(&display.label) == self.preview_display.as_ref())
            .unwrap_or(0) as isize;
        let next = (current + step).rem_euclid(with_output.len() as isize) as usize;
        self.preview_display = Some(with_output[next].label.clone());
        self.show_preview();
    }

    /// Updates the sidebar preview: which display, and its image.
    pub(crate) fn show_preview(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let with_output: Vec<&DisplayInfo> = self
            .displays
            .iter()
            .filter(|display| display.has_output)
            .collect();
        if !with_output
            .iter()
            .any(|display| Some(&display.label) == self.preview_display.as_ref())
        {
            self.preview_display = with_output.first().map(|display| display.label.clone());
        }
        let Some(display) = with_output
            .into_iter()
            .find(|display| Some(&display.label) == self.preview_display.as_ref())
        else {
            let output_preview = ui.global::<ui::OutputPreview>();
            output_preview.set_has_image(false);
            output_preview.set_message("Not showing on any display".into());
            output_preview.set_label("No output".into());
            return;
        };
        ui.global::<ui::OutputPreview>()
            .set_label(self.display_name(&display.label).into());
        ui.global::<ui::OutputPreview>()
            .set_message(String::new().into());
        let (width, height) = (display.width.max(1), display.height.max(1));
        ui.global::<ui::OutputPreview>()
            .set_aspect(width as f32 / height as f32);

        self.preview_serial += 1;
        match self
            .live
            .visible_slide()
            .and_then(|index| self.presentation.slides_with_decks().nth(index))
        {
            Some((slide, deck)) => {
                let preview_height = (PREVIEW_WIDTH as u64 * height as u64 / width as u64).max(1);
                // What this display shows: with its screen, if it has one
                // (ADR-0010).
                let screen = self
                    .display_screens
                    .iter()
                    .find(|chosen| chosen.display == display.label);
                let slide = match (screen, self.live.visible_slide()) {
                    (Some(chosen), Some(index)) => {
                        let slides: Vec<Slide> = self.presentation.slides().cloned().collect();
                        chosen.screen.screen_view(&slides, index, deck.slide_size)
                    }
                    _ => Slide::clone(slide),
                };
                self.previews.request(previews::Job {
                    purpose: Purpose::OutputPreview {
                        serial: self.preview_serial,
                    },
                    slide,
                    slide_size: deck.slide_size,
                    caret_box: None,
                    width: PREVIEW_WIDTH,
                    height: preview_height as u32,
                });
            }
            // Black, cleared or nothing live: the box is simply black.
            None => ui.global::<ui::OutputPreview>().set_has_image(false),
        }
    }
}
