//! Pop-out previews: windows on the computer's own screen that show what a
//! display shows (`Command::PopOutPreview`, ADR-0003). The display draws its
//! picture into the preview's mirror texture with each of its own frames,
//! and the preview then draws once, at its own display's pace.

use crate::app::UserEvent;
use crate::app::running::Running;
use crate::gpu::frame_stats::FrameStats;
use crate::gpu::preview::PreviewSurface;
use crate::gpu::preview_header::HEADER_HEIGHT;
use crate::gpu::surface::FrameOutcome;
use protocol::{Backdrop, BackdropStop, PreviewLook};
use slide_render::SlideRenderer;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

/// How wide a preview opens, in points.
const OPEN_WIDTH: f64 = 640.0;
/// Room left and right of the picture together, and below it, in points
/// (see `gpu::preview`).
const MARGINS: f64 = 40.0;
const BOTTOM_MARGIN: f64 = 20.0;
/// The name's and the frame times' sizes, in points.
const TITLE_SIZE: f32 = 13.0;
const INFO_SIZE: f32 = 11.0;
/// A frame that couldn't be drawn (the window not on screen yet, as when
/// it has just opened) is tried again after this, a few times.
const RETRY_AFTER: Duration = Duration::from_millis(250);
const RETRIES: u8 = 4;

/// A pop-out preview window, and the display it shows.
pub(crate) struct Preview {
    /// The display's label.
    pub(crate) display: String,
    /// The display's name, at the top.
    title: String,
    pub(crate) surface: PreviewSurface,
    /// The display's frame times, shown at the top whether or not
    /// `--debug` is on.
    pub(crate) stats: FrameStats,
    stats_label: String,
    /// What the row at the top was last drawn with: the frame times shown
    /// and the window's pixels per point.
    shown_info: String,
    shown_scale: f64,
    retry_at: Option<Instant>,
    retries_left: u8,
}

/// A preview asked for, opened once the event loop can make windows.
pub(crate) struct PreviewRequest {
    pub(crate) display: String,
    pub(crate) title: String,
}

/// How previews look until the operator says (its Dark theme).
pub(crate) fn default_look() -> PreviewLook {
    PreviewLook {
        backdrop: Backdrop {
            angle: 0,
            stops: vec![BackdropStop {
                color: [0x13, 0x13, 0x15],
                percent: 0,
            }],
        },
        text: [0xF2, 0xF2, 0xF7],
        muted_text: [0xA3, 0xA3, 0xA9],
    }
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
                if preview.title != request.title {
                    preview.surface.window().set_title(&request.title);
                    preview.title = request.title;
                    // Drawn again with the new name.
                    preview.shown_scale = 0.0;
                }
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
                (OPEN_WIDTH - MARGINS) / aspect + f64::from(HEADER_HEIGHT) + BOTTOM_MARGIN,
            ))
            .with_min_inner_size(LogicalSize::new(240.0, 160.0));
        #[cfg(target_os = "macos")]
        let attributes = crate::displays::macos::title_bar_in_window(attributes);
        let window = Arc::new(event_loop.create_window(attributes)?);
        let proxy = self.proxy.clone();
        let window_id = window.id();
        let surface =
            PreviewSurface::new(gpu, window.clone(), self.preview_look.clone(), move || {
                let _ = proxy.send_event(UserEvent::FrameReady(window_id));
            })?;
        window.focus_window();
        surface.want_frame();
        let now = Instant::now();
        Ok(Preview {
            display: request.display,
            title: request.title,
            surface,
            stats: FrameStats::new(now),
            stats_label: String::new(),
            shown_info: String::new(),
            shown_scale: 0.0,
            // Once more shortly: a new window may not take its first frame.
            retry_at: Some(now + RETRY_AFTER),
            retries_left: RETRIES,
        })
    }

    /// The operator's theme changed: open previews follow.
    pub(crate) fn set_preview_look(&mut self, look: PreviewLook) {
        if look == self.preview_look {
            return;
        }
        for preview in &mut self.previews {
            preview.surface.set_look(look.clone());
            preview.surface.want_frame();
        }
        self.preview_look = look;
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

    /// Tries again the previews whose last frame couldn't be drawn.
    pub(crate) fn retry_previews(&mut self, now: Instant) {
        for preview in &mut self.previews {
            if preview.retry_at.is_some_and(|at| at <= now) {
                preview.retry_at = None;
                preview.surface.want_frame();
            }
        }
    }

    /// When the next preview is to be tried again, if any.
    pub(crate) fn next_preview_retry(&self) -> Option<Instant> {
        self.previews
            .iter()
            .filter_map(|preview| preview.retry_at)
            .min()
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
        let now = Instant::now();
        if let Some(label) = preview.stats.take_label(now) {
            preview.stats_label = label;
        }
        let info = info_text(display_size, &preview.stats_label);
        let scale = preview.surface.window().scale_factor();
        if scale != preview.shown_scale || info != preview.shown_info {
            let renderer = self.badge_renderer.get_or_insert_with(SlideRenderer::new);
            if scale != preview.shown_scale {
                match renderer.render_label(&preview.title, TITLE_SIZE * scale as f32) {
                    Ok(image) => preview.surface.set_title(gpu, &image),
                    Err(error) => tracing::warn!(%error, "could not draw a preview's name"),
                }
            }
            match renderer.render_label(&info, INFO_SIZE * scale as f32) {
                Ok(image) => preview.surface.set_info(gpu, &image),
                Err(error) => tracing::warn!(%error, "could not draw a preview's frame times"),
            }
            preview.shown_scale = scale;
            preview.shown_info = info;
        }
        match preview.surface.draw(gpu, frame, display_size) {
            FrameOutcome::Presented => preview.retries_left = RETRIES,
            FrameOutcome::Retry => preview.surface.want_frame(),
            FrameOutcome::Skipped => {
                // Not on screen yet (or hidden): try again a few times, then
                // wait for the window system to say it's visible.
                if preview.retries_left > 0 {
                    preview.retries_left -= 1;
                    preview.retry_at = Some(now + RETRY_AFTER);
                }
            }
        }
        true
    }
}

/// The row's right end: the display's size, then its frame times once it
/// has drawn while the preview was open.
pub(crate) fn info_text(display_size: (u32, u32), stats: &str) -> String {
    let size = format!("{} × {}", display_size.0, display_size.1);
    if stats.is_empty() {
        size
    } else {
        format!("{size}  |  {stats}")
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/previews.rs"]
mod tests;
