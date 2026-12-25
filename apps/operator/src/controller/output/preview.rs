//! The sidebar's picture of what a display shows.

use crate::controller::Controller;
use crate::previews::{self, Purpose};
use crate::ui;
use model::{Presentation, Screen, Slide, SlideSize};
use protocol::{Backdrop, BackdropStop, Command, DisplayInfo, PreviewLook};
use slint::{Brush, ComponentHandle};

/// Width of the sidebar's output preview image.
const PREVIEW_WIDTH: u32 = 512;

impl Controller {
    /// The sidebar's ◀ (-1) and ▶ (+1) buttons.
    pub fn cycle_preview(&mut self, step: isize) {
        let with_output: Vec<DisplayInfo> = self.showing_outputs();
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

    /// The preview's pop-out button: a window on this computer's screen
    /// showing what the display shows.
    pub fn pop_out_preview(&self) {
        let Some(display) = &self.preview_display else {
            return;
        };
        self.link.send(Command::PopOutPreview {
            display: display.clone(),
            title: self.display_name(display),
        });
    }

    /// Tells the output engine how pop-out previews look: the window's
    /// theme. Sent after connecting and when the theme changes.
    pub(crate) fn send_preview_look(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let theme = ui.global::<ui::Theme>();
        let rgb = |color: slint::Color| [color.red(), color.green(), color.blue()];
        self.link.send(Command::SetPreviewLook {
            look: PreviewLook {
                backdrop: backdrop_of(&theme.get_backdrop()),
                text: rgb(theme.get_text()),
                muted_text: rgb(theme.get_muted_text()),
            },
        });
    }

    /// Updates the sidebar preview: which display, and its image.
    pub(crate) fn show_preview(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let with_output: Vec<DisplayInfo> = self.showing_outputs();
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
            output_preview.set_can_pop_out(false);
            return;
        };
        ui.global::<ui::OutputPreview>().set_can_pop_out(true);
        ui.global::<ui::OutputPreview>()
            .set_label(self.display_name(&display.label).into());
        ui.global::<ui::OutputPreview>()
            .set_message(String::new().into());
        let (width, height) = (display.width.max(1), display.height.max(1));
        ui.global::<ui::OutputPreview>()
            .set_aspect(width as f32 / height as f32);

        self.preview_serial += 1;
        let screen = self
            .display_screens
            .iter()
            .find(|chosen| chosen.display == display.label)
            .map(|chosen| &chosen.screen);
        let shown = self.live.visible_slide().and_then(|index| {
            shown_on_display(&self.presentation, index, screen, self.ccli_license())
        });
        match shown {
            Some((slide, slide_size)) => {
                let preview_height = (PREVIEW_WIDTH as u64 * height as u64 / width as u64).max(1);
                self.previews.request(previews::Job {
                    purpose: Purpose::OutputPreview {
                        serial: self.preview_serial,
                    },
                    slide,
                    slide_size,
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

/// What a display shows while slide `index` (in running order) is live,
/// and the slide's size: with its `screen`, if it has one (ADR-0010).
/// Boxes showing a slide's words or the song's details show them, as on
/// the display; timers and clocks keep their stand-ins, which only the
/// output engine fills in.
pub(crate) fn shown_on_display(
    presentation: &Presentation,
    index: usize,
    screen: Option<&Screen>,
    ccli_license: Option<u32>,
) -> Option<(Slide, SlideSize)> {
    let (slide, deck) = presentation.slides_with_decks().nth(index)?;
    let slides: Vec<Slide> = presentation.slides().cloned().collect();
    let song_info = deck.info.shown_lines(ccli_license);
    let shown = match screen {
        Some(screen) => screen.screen_view(&slides, index, deck.slide_size, &song_info),
        None => slide
            .with_text_sources(&slides, index, &song_info)
            .unwrap_or_else(|| slide.clone()),
    };
    Some((shown, deck.slide_size))
}

/// The theme's backdrop as the output engine draws it: a linear gradient,
/// or one flat color.
fn backdrop_of(brush: &Brush) -> Backdrop {
    let stop = |color: slint::Color, position: f32| BackdropStop {
        color: [color.red(), color.green(), color.blue()],
        percent: (position.clamp(0.0, 1.0) * 100.0).round() as u8,
    };
    match brush {
        Brush::LinearGradient(gradient) => Backdrop {
            angle: (gradient.angle().rem_euclid(360.0).round() as u16) % 360,
            stops: gradient
                .stops()
                .map(|gradient_stop| stop(gradient_stop.color, gradient_stop.position))
                .collect(),
        },
        other => Backdrop {
            angle: 0,
            stops: vec![stop(other.color(), 0.0)],
        },
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/controller/output/preview.rs"]
mod tests;
