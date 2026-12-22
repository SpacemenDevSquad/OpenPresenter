//! The pointer over a display: its close button, and hiding it.

use crate::app::running::Running;
use crate::gpu::badge::Corner;
use slide_render::SlideRenderer;
use std::time::{Duration, Instant};
use winit::window::WindowId;

/// How long the mouse pointer and the ✕ stay visible on an output window
/// after the mouse last moved over it.
const CURSOR_IDLE: Duration = Duration::from_secs(3);

/// Font size of the ✕ that removes a display, in logical pixels.
const CLOSE_BUTTON_FONT_SIZE: f32 = 40.0;

/// True if a point (window pixels) lies in a rectangle (left, top, right,
/// bottom).
fn hits(rect: [f32; 4], (x, y): (f32, f32)) -> bool {
    x >= rect[0] && x <= rect[2] && y >= rect[1] && y <= rect[3]
}

impl Running {
    /// The mouse moved over an output window: show the pointer, and the ✕
    /// on the output it is over, for a few seconds.
    pub(crate) fn pointer_moved(&mut self, window_id: WindowId, position: (f32, f32)) {
        let Some(index) = self
            .outputs
            .iter()
            .position(|output| output.window().id() == window_id && output.contains(position))
        else {
            return;
        };
        let output = &mut self.outputs[index];
        let was_shown = output.pointer_until.is_some();
        output.pointer_until = Some(Instant::now() + CURSOR_IDLE);
        // In the output's own pixels, as its ✕ is placed.
        output.pointer_position = Some((
            position.0 - output.origin.0 as f32,
            position.1 - output.origin.1 as f32,
        ));
        output.window().set_cursor_visible(true);
        if was_shown {
            return;
        }
        let scale = output.window().scale_factor() as f32;
        let image = self
            .badge_renderer
            .get_or_insert_with(SlideRenderer::new)
            .render_label("  ×  ", CLOSE_BUTTON_FONT_SIZE * scale);
        let output = &mut self.outputs[index];
        if let (Ok(image), Some(gpu)) = (image, &self.gpu) {
            output
                .surface
                .set_badge(gpu, Corner::TopRight, Some(&image));
            output.window().request_redraw();
        }
    }

    /// Hides the ✕ on outputs where the mouse has been still for a while,
    /// and the pointer once it is still over the whole window.
    pub(crate) fn hide_idle_pointers(&mut self, now: Instant) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        for index in 0..self.outputs.len() {
            let output = &mut self.outputs[index];
            if output.pointer_until.is_some_and(|until| until <= now) {
                output.pointer_until = None;
                output.surface.set_badge(gpu, Corner::TopRight, None);
                output.window().request_redraw();
                let window_id = output.window().id();
                let still = self
                    .outputs
                    .iter()
                    .filter(|output| output.window().id() == window_id)
                    .all(|output| output.pointer_until.is_none());
                if still {
                    self.outputs[index].window().set_cursor_visible(false);
                }
            }
        }
    }

    /// A click on an output window: on an output's ✕, its display is
    /// removed (all of it, if split).
    pub(crate) fn clicked(&mut self, window_id: WindowId) {
        let on_close_button = self.outputs.iter().find(|output| {
            output.window().id() == window_id
                && output
                    .surface
                    .badge_rect(Corner::TopRight)
                    .zip(output.pointer_position)
                    .is_some_and(|(rect, position)| hits(rect, position))
        });
        if let Some(output) = on_close_button {
            let label = output.display.clone();
            tracing::info!(display = %label, "✕ clicked on the output window");
            self.remove_display(&label);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/pointer.rs"]
mod tests;
