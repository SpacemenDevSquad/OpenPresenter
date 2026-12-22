//! When each display is drawn again.

use crate::app::content::image::Content;
use crate::app::content::update::OVERLAY_FONT_SIZE;
use crate::app::running::Running;
use crate::app::transition::shader_style;
use crate::displays::ring;
use crate::gpu::badge::Corner;
use crate::gpu::surface::{FrameOutcome, PropDraw};
use std::sync::mpsc;
use std::time::Instant;
use winit::window::WindowId;

/// When a window needs its next frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NextRedraw {
    /// Right away: a fade is running, or the surface was just rebuilt.
    Now,
    /// The frame was skipped because the window wasn't visible (for example
    /// a projector still waking up). Draw as soon as it is.
    WhenVisible,
    /// Nothing more to draw until something changes.
    Done,
}

/// Decides when a window needs its next frame, after trying to draw one.
///
/// A skipped frame always waits for the window to become visible, even
/// mid-fade: retrying a hidden window at once would spin the CPU.
fn next_redraw(outcome: FrameOutcome, animating: bool) -> NextRedraw {
    match outcome {
        FrameOutcome::Retry => NextRedraw::Now,
        FrameOutcome::Skipped => NextRedraw::WhenVisible,
        FrameOutcome::Presented if animating => NextRedraw::Now,
        FrameOutcome::Presented => NextRedraw::Done,
    }
}

impl Running {
    /// When the window thread next needs to wake up: the next display
    /// check, the end of a trial, or hiding an idle pointer.
    pub(crate) fn next_wake(&self) -> Instant {
        self.trials
            .iter()
            .map(|(_, ends)| *ends)
            .chain(
                self.outputs
                    .iter()
                    .filter_map(|output| output.pointer_until),
            )
            .chain(self.playback_wake())
            .chain(self.next_clock)
            .chain(self.next_preview_retry())
            .fold(self.next_check, Instant::min)
    }

    /// Asks for a window's next frame buffer; [`Running::redraw`] draws
    /// into it when it arrives.
    pub(crate) fn want_frame(&self, window_id: WindowId) {
        let target = self
            .windows
            .iter()
            .find(|window| window.window.id() == window_id)
            .map(|window| &window.target)
            .or_else(|| {
                self.ring
                    .iter()
                    .flat_map(|ring| &ring.strips)
                    .find(|(window, _)| window.id() == window_id)
                    .map(|(_, target)| target)
            });
        if let Some(target) = target {
            target.want_frame();
        }
    }

    /// Draws a window's frame, once its frame buffer has arrived: each of
    /// its outputs in its own rectangle, in one pass.
    pub(crate) fn redraw(&mut self, window_id: WindowId) {
        let now = Instant::now();
        let Some(gpu) = &self.gpu else {
            return;
        };
        if let Some(ring) = &mut self.ring
            && let Some((window, strip)) = ring
                .strips
                .iter_mut()
                .find(|(window, _)| window.id() == window_id)
        {
            // Solid red: one frame is enough.
            let size = window.inner_size();
            if strip.resize(gpu, size.width, size.height) {
                // The frame fetched before the resize was dropped.
                return;
            }
            if let Some(frame) = strip.take_frame() {
                let [red, green, blue, _] = ring::COLOR.map(|channel| f64::from(channel) / 255.0);
                let _ = strip.fill(
                    gpu,
                    frame,
                    wgpu::Color {
                        r: red,
                        g: green,
                        b: blue,
                        a: 1.0,
                    },
                );
            }
            return;
        }
        let Some(window_index) = self
            .windows
            .iter()
            .position(|window| window.window.id() == window_id)
        else {
            return;
        };
        let Some(frame) = self.windows[window_index].target.take_frame() else {
            return;
        };
        let display = self.windows[window_index].label.clone();
        // Each output fades at its screen's pace, if it has its own.
        let amounts: Vec<(usize, f32)> = self
            .outputs
            .iter()
            .enumerate()
            .filter(|(_, output)| output.display == display)
            .map(|(index, output)| (index, self.fade_amount(output, now)))
            .collect();
        let frame = match self.windows[window_index].target.open(gpu, frame) {
            Ok(frame) => frame,
            Err(outcome) => {
                self.after_frame(window_index, outcome, false);
                return;
            }
        };

        // Each output's numbers for this frame, and its pop-out preview's
        // mirror if it has one.
        let mut drawn = Vec::new();
        for (index, amount) in amounts {
            let output = &mut self.outputs[index];
            if let (Some(stats), Some(renderer)) = (&mut output.stats, &mut self.label_renderer)
                && let Some(label) = stats.take_label(now)
            {
                let font_size = OVERLAY_FONT_SIZE * output.window().scale_factor() as f32;
                match renderer.render_label(&label, font_size) {
                    Ok(image) => output.surface.set_badge(gpu, Corner::TopLeft, Some(&image)),
                    Err(error) => tracing::warn!(%error, "could not draw debug overlay"),
                }
            }
            // Props over the picture, as far on as each is (ADR-0014).
            let size = output.surface.size();
            let mut props = Vec::new();
            let mut props_moving = false;
            for prop in self.props.iter() {
                let Some(turn) = output
                    .prop_transitions
                    .iter()
                    .find(|turn| turn.id == prop.id)
                else {
                    continue;
                };
                props_moving |= turn.running(now);
                let on = turn.amount(now);
                if on > 0.001
                    && let Some((version, view)) = self.prop_images.get(&(prop.id, size))
                {
                    props.push(PropDraw {
                        key: (prop.id, *version),
                        view,
                        amount: on,
                        // None cuts: the amount is only ever 0 or 1.
                        style: shader_style(&turn.transition).unwrap_or((0, 0)),
                    });
                }
            }
            output.surface.set_props(gpu, &props);
            output.surface.prepare(gpu, amount);
            let mirror = self
                .previews
                .iter_mut()
                .find(|preview| preview.display == output.label)
                .map(|preview| preview.surface.mirror(gpu, size, output.surface.format()));
            drawn.push((index, amount < 1.0 || props_moving, mirror));
        }

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("outputs"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Black where an output is turned off; the others
                        // cover their part. Clearing instead of loading
                        // saves reading the old frame back on tiled GPUs.
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for (index, _, _) in &drawn {
                let output = &self.outputs[*index];
                let (width, height) = output.surface.size();
                pass.set_viewport(
                    output.origin.0 as f32,
                    output.origin.1 as f32,
                    width as f32,
                    height as f32,
                    0.0,
                    1.0,
                );
                output.surface.record(gpu, &mut pass);
            }
        }
        for (index, _, mirror) in &drawn {
            if let Some(mirror) = mirror {
                self.outputs[*index]
                    .surface
                    .encode(gpu, &mut encoder, mirror);
            }
        }
        let outcome = self.windows[window_index]
            .target
            .present(gpu, frame, encoder);
        let finished = Instant::now();

        let mut animating_any = false;
        for (index, animating, mirror) in drawn {
            let output = &mut self.outputs[index];
            // A playing video draws frame after frame too: they count towards
            // the overlay's frames per second like a fade's.
            let moving = animating || output.composer.is_some();
            if outcome == FrameOutcome::Presented {
                if let Some(stats) = &mut output.stats {
                    // The wait for the display's refresh happened before
                    // `now`, on its frame thread: this is all work.
                    stats.record(finished, finished - now, output.moving);
                }
                if mirror.is_some()
                    && let Some(preview) = self
                        .previews
                        .iter_mut()
                        .find(|preview| preview.display == output.label)
                {
                    // Its frame times are shown at its top, even without
                    // --debug.
                    preview
                        .stats
                        .record(finished, finished - now, output.moving);
                    preview.surface.want_frame();
                }
                if !self.startup_logged && matches!(output.showing, Some(Content::Slide { .. })) {
                    self.startup_logged = true;
                    tracing::info!(
                        elapsed_ms = self.launched.elapsed().as_millis(),
                        "first slide on screen (fade starting)"
                    );
                }
                if !animating {
                    // Fade done on this output: release the old image.
                    output.surface.settle(gpu);
                }
            }
            output.animating = animating;
            output.moving = moving;
            animating_any |= animating;
        }
        self.after_frame(window_index, outcome, animating_any);
    }

    /// After trying to draw a window's frame: when it needs the next one.
    fn after_frame(&mut self, window_index: usize, outcome: FrameOutcome, animating: bool) {
        let window = &mut self.windows[window_index];
        window.missed_frame = false;
        match next_redraw(outcome, animating) {
            NextRedraw::Now => window.target.want_frame(),
            NextRedraw::WhenVisible => window.missed_frame = true,
            NextRedraw::Done => {}
        }
    }

    /// The OS says a window became visible: draw the frame it missed.
    pub(crate) fn window_visible(&mut self, window_id: WindowId) {
        // Ring strips are drawn once and skipped while hidden (macOS reports
        // new windows as hidden at first), so draw them when they show up.
        if let Some((window, _)) = self
            .ring
            .iter()
            .flat_map(|ring| &ring.strips)
            .find(|(window, _)| window.id() == window_id)
        {
            window.request_redraw();
            return;
        }
        if let Some(window) = self
            .windows
            .iter_mut()
            .find(|window| window.window.id() == window_id)
            && window.missed_frame
        {
            tracing::debug!(display = %window.label, "window visible again, drawing missed frame");
            window.window.request_redraw();
        }
    }
}

/// Keeps the display from sleeping until the returned sender is dropped.
///
/// Runs on its own thread because on Linux this talks to D-Bus, which can
/// take a moment, and startup must not wait for it. On Windows the request
/// belongs to the thread that made it, so that thread stays alive.
pub(crate) fn keep_display_awake() -> mpsc::Sender<()> {
    let (stop, stopped) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("keep-awake".into())
        .spawn(move || {
            let guard = keepawake::Builder::default()
                .display(true)
                .idle(true)
                .reason("Showing slides")
                .app_name("OpenPresenter")
                .app_reverse_domain("org.openpresenter.OpenPresenter")
                .create();
            match &guard {
                Ok(_) => tracing::debug!("display will stay awake"),
                Err(error) => {
                    tracing::warn!(%error, "could not keep the display awake; it may sleep");
                }
            }
            // Blocks until the sender is dropped (app closing).
            let _ = stopped.recv();
            drop(guard);
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not start keep-awake thread; the display may sleep");
    }
    stop
}

#[cfg(test)]
#[path = "../../tests/unit/app/redraw.rs"]
mod tests;
