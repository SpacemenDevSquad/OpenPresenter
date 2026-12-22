//! Pop-out previews: windows on the computer's own screen that show what a
//! display shows (`Command::PopOutPreview`). The display draws its picture
//! into the preview's mirror texture with each of its own frames, and the
//! preview then draws once, at its own display's pace.

use crate::app::UserEvent;
use crate::app::running::Running;
use crate::gpu::preview::PreviewSurface;
use crate::gpu::surface::FrameOutcome;
use protocol::Backdrop;
use std::sync::Arc;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

/// How wide a preview opens, in points.
const OPEN_WIDTH: f64 = 640.0;
/// Room around the picture, in points, on both sides together (see
/// `gpu::preview`).
const MARGINS: f64 = 40.0;

/// A pop-out preview window, and the display it shows.
pub(crate) struct Preview {
    /// The display's label.
    pub(crate) display: String,
    pub(crate) surface: PreviewSurface,
}

/// A preview asked for, opened once the event loop can make windows.
pub(crate) struct PreviewRequest {
    pub(crate) display: String,
    pub(crate) title: String,
    pub(crate) backdrop: Backdrop,
}

impl Running {
    /// Opens the previews asked for, or brings forward those already open.
    pub(crate) fn open_previews(&mut self, event_loop: &ActiveEventLoop) {
        for request in std::mem::take(&mut self.preview_requests) {
            if let Some(preview) = self
                .previews
                .iter_mut()
                .find(|preview| preview.display == request.display)
            {
                preview.surface.window().set_title(&request.title);
                preview.surface.set_backdrop(request.backdrop);
                preview.surface.window().focus_window();
                preview.surface.want_frame();
                continue;
            }
            let Some(output) = self
                .outputs
                .iter()
                .find(|output| output.label == request.display)
            else {
                tracing::debug!(display = %request.display, "no output to preview");
                continue;
            };
            let display_size = output.surface.size();
            let output_window = output.window().clone();
            let label = request.display.clone();
            match self.open_preview(event_loop, request, display_size) {
                Ok(preview) => {
                    tracing::info!(display = %label, "preview opened");
                    self.previews.push(preview);
                    // Its picture comes with the display's next frame.
                    output_window.request_redraw();
                }
                Err(error) => {
                    tracing::error!(display = %label, "could not open preview: {error:#}")
                }
            }
        }
    }

    fn open_preview(
        &mut self,
        event_loop: &ActiveEventLoop,
        request: PreviewRequest,
        display_size: (u32, u32),
    ) -> anyhow::Result<Preview> {
        let Some(gpu) = &mut self.gpu else {
            anyhow::bail!("graphics aren't ready");
        };
        let aspect = f64::from(display_size.0.max(1)) / f64::from(display_size.1.max(1));
        let attributes = Window::default_attributes()
            .with_title(&request.title)
            .with_inner_size(LogicalSize::new(
                OPEN_WIDTH,
                (OPEN_WIDTH - MARGINS) / aspect + MARGINS,
            ))
            .with_min_inner_size(LogicalSize::new(240.0, 160.0));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let proxy = self.proxy.clone();
        let window_id = window.id();
        let surface = PreviewSurface::new(gpu, window.clone(), request.backdrop, move || {
            let _ = proxy.send_event(UserEvent::FrameReady(window_id));
        })?;
        window.focus_window();
        surface.want_frame();
        Ok(Preview {
            display: request.display,
            surface,
        })
    }

    /// Closes a preview window. Returns false if it isn't one.
    pub(crate) fn close_preview(&mut self, window_id: WindowId) -> bool {
        let before = self.previews.len();
        self.previews
            .retain(|preview| preview.surface.window().id() != window_id);
        self.previews.len() != before
    }

    /// Previews of displays no longer shown close with them.
    pub(crate) fn close_orphan_previews(&mut self) {
        let outputs = &self.outputs;
        self.previews.retain(|preview| {
            let shown = outputs.iter().any(|output| output.label == preview.display);
            if !shown {
                tracing::info!(display = %preview.display, "preview closed with its display");
            }
            shown
        });
    }

    /// A preview window changed size. Returns false if it isn't one.
    pub(crate) fn preview_resized(&mut self, window_id: WindowId, width: u32, height: u32) -> bool {
        let Some(preview) = self
            .previews
            .iter_mut()
            .find(|preview| preview.surface.window().id() == window_id)
        else {
            return false;
        };
        if let Some(gpu) = &self.gpu
            && preview.surface.resize(gpu, width, height)
        {
            preview.surface.want_frame();
            // The picture is drawn again at the new size.
            if let Some(output) = self
                .outputs
                .iter()
                .find(|output| output.label == preview.display)
            {
                output.window().request_redraw();
            }
        }
        true
    }

    /// Asks for a preview's next frame. Returns false if it isn't one.
    pub(crate) fn want_preview_frame(&self, window_id: WindowId) -> bool {
        let Some(preview) = self
            .previews
            .iter()
            .find(|preview| preview.surface.window().id() == window_id)
        else {
            return false;
        };
        preview.surface.want_frame();
        true
    }

    /// Draws a preview, once its frame buffer has arrived. Returns false if
    /// the window isn't one.
    pub(crate) fn redraw_preview(&mut self, window_id: WindowId) -> bool {
        let Some(preview) = self
            .previews
            .iter_mut()
            .find(|preview| preview.surface.window().id() == window_id)
        else {
            return false;
        };
        let (Some(gpu), Some(frame)) = (&self.gpu, preview.surface.take_frame()) else {
            return true;
        };
        let Some(display_size) = self
            .outputs
            .iter()
            .find(|output| output.label == preview.display)
            .map(|output| output.surface.size())
        else {
            return true;
        };
        if preview.surface.draw(gpu, frame, display_size) == FrameOutcome::Retry {
            preview.surface.want_frame();
        }
        true
    }
}
