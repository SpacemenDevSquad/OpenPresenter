//! Opening, closing and resizing the window on each display.

use crate::app::UserEvent;
use crate::app::display_setup::{
    DisplaySummary, OutputChanges, display_infos, plan_output_changes, screen_of,
};
use crate::app::running::{Output, Ring, Running};
use crate::displays::connected::{ConnectedDisplay, Geometry};
use crate::displays::ring;
use crate::gpu::device::Gpu;
use crate::gpu::frame_stats::FrameStats;
use crate::gpu::surface::OutputSurface;
use protocol::Event;
use std::sync::Arc;
use std::time::Instant;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

impl Running {
    /// Draws the red ring on the highlighted display, or removes it.
    pub(crate) fn refresh_ring(
        &mut self,
        event_loop: &ActiveEventLoop,
        connected: &[ConnectedDisplay],
    ) {
        if self.ring.as_ref().map(|ring| &ring.label) == self.highlight.as_ref() {
            return;
        }
        self.ring = None;
        let Some(label) = self.highlight.clone() else {
            return;
        };
        let Some(display) = connected.iter().find(|display| display.label == label) else {
            return;
        };
        if !ring::supported(event_loop) {
            tracing::debug!("this platform can't place the highlight ring");
            return;
        }
        let mut strips = Vec::new();
        for edge in ring::EDGES {
            let result = event_loop
                .create_window(ring::window_attributes(&display.monitor, edge))
                .map_err(anyhow::Error::from)
                .and_then(|window| {
                    let window = Arc::new(window);
                    ring::place(&window, &display.monitor, edge)?;
                    let mut surface = self.surface_for(event_loop, window.clone())?;
                    if let Some(gpu) = &self.gpu {
                        let red = gpu.solid(ring::COLOR);
                        surface.set_images(gpu, red.clone(), red);
                    }
                    window.request_redraw();
                    Ok(surface)
                });
            match result {
                Ok(surface) => strips.push(surface),
                Err(error) => tracing::warn!("could not draw the highlight ring: {error:#}"),
            }
        }
        self.ring = Some(Ring { label, strips });
    }

    /// Opens and closes output windows so that exactly the wanted,
    /// connected displays have one, then sends clients the display list if
    /// it changed.
    pub(crate) fn refresh_outputs(
        &mut self,
        event_loop: &ActiveEventLoop,
        connected: &[ConnectedDisplay],
    ) {
        self.connected = connected.to_vec();
        let mut wanted = self.setup.labels();
        for (label, _) in &self.trials {
            if !wanted.contains(label) {
                wanted.push(label.clone());
            }
        }
        let connected_geometry: Vec<(String, Geometry)> = connected
            .iter()
            .map(|display| (display.label.clone(), display.geometry()))
            .collect();
        let open_geometry: Vec<(String, Geometry)> = self
            .outputs
            .iter()
            .map(|output| (output.label.clone(), output.geometry))
            .collect();
        let changes = plan_output_changes(&wanted, &connected_geometry, &open_geometry);
        if changes != OutputChanges::default() {
            for label in &changes.close {
                tracing::info!(display = %label, "closing output");
            }
            self.outputs
                .retain(|output| !changes.close.contains(&output.label));
            self.close_orphan_previews();
            for label in &changes.open {
                let Some(display) = connected.iter().find(|display| &display.label == label) else {
                    continue;
                };
                match self.open_output(event_loop, display) {
                    Ok(output) => self.outputs.push(output),
                    Err(error) => {
                        tracing::error!(display = %label, "could not open output: {error:#}")
                    }
                }
            }
            self.sizes_changed();
            self.update(Instant::now());
        }

        let summaries: Vec<DisplaySummary> = connected
            .iter()
            .map(|display| {
                let geometry = display.geometry();
                DisplaySummary {
                    label: display.label.clone(),
                    width: geometry.width,
                    height: geometry.height,
                    refresh_hz: display
                        .monitor
                        .refresh_rate_millihertz()
                        .map(|millihertz| (millihertz + 500) / 1000),
                    primary: display.primary,
                    capture: screen_of(display, false).map(|screen| protocol::CaptureSpot {
                        index: screen.index,
                        x: screen.rect.0,
                        y: screen.rect.1,
                        width: screen.rect.2,
                        height: screen.rect.3,
                    }),
                }
            })
            .collect();
        let with_output: Vec<&str> = self
            .outputs
            .iter()
            .map(|output| output.label.as_str())
            .collect();
        let trials: Vec<&str> = self
            .trials
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        let infos = display_infos(&summaries, &self.setup, &trials, &with_output);
        if infos != self.displays {
            self.displays = infos.clone();
            self.broadcast(Event::DisplaysChanged { displays: infos });
        }
        // Outputs opened, closed or resized, or a display to capture came
        // or went (ADR-0013).
        self.refresh_live_pool();
    }

    fn open_output(
        &mut self,
        event_loop: &ActiveEventLoop,
        target: &ConnectedDisplay,
    ) -> anyhow::Result<Output> {
        tracing::info!(display = %target.label, "opening output");
        let window = Arc::new(event_loop.create_window(output_window_attributes(&target.monitor))?);
        #[cfg(target_os = "macos")]
        crate::displays::macos::cover_display(&window, &target.monitor)?;
        window.set_cursor_visible(false);
        window.set_visible(true);

        let surface = self.surface_for(event_loop, window.clone())?;
        window.request_redraw();
        Ok(Output {
            label: target.label.clone(),
            geometry: target.geometry(),
            surface,
            showing: None,
            transition: None,
            prop_transitions: Vec::new(),
            animating: false,
            moving: false,
            missed_frame: false,
            pointer_until: None,
            pointer_position: None,
            composer: None,
            stats: self
                .label_renderer
                .is_some()
                .then(|| FrameStats::new(Instant::now())),
        })
    }

    /// A drawing surface for `window`, opening the GPU device first if this
    /// is the first window.
    fn surface_for(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: Arc<Window>,
    ) -> anyhow::Result<OutputSurface> {
        let proxy = self.proxy.clone();
        let window_id = window.id();
        let frame_ready = move || {
            let _ = proxy.send_event(UserEvent::FrameReady(window_id));
        };
        if let Some(gpu) = &mut self.gpu {
            return gpu.create_surface(window, frame_ready);
        }
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(event_loop.owned_display_handle()),
            ));
        let (gpu, surface) = Gpu::new(instance, window, frame_ready)?;
        tracing::info!(
            adapter = gpu.adapter_summary(),
            elapsed_ms = self.launched.elapsed().as_millis(),
            "graphics ready"
        );
        self.gpu = Some(gpu);
        Ok(surface)
    }

    pub(crate) fn resized(&mut self, window_id: WindowId, width: u32, height: u32) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        let Some(output) = self
            .outputs
            .iter_mut()
            .find(|output| output.window().id() == window_id)
        else {
            return;
        };
        if !output.surface.resize(gpu, width, height) {
            return;
        }
        // Its image now has the wrong size. Until the redrawn one arrives,
        // the old image stays up, stretched.
        output.showing = None;
        output.window().request_redraw();
        tracing::debug!(display = %output.label, width, height, "output resized");
        self.sizes_changed();
        self.update(Instant::now());
    }

    /// Called when outputs open, close or change size: queued drawings for
    /// sizes no longer in use can be skipped, and missing ones requested.
    fn sizes_changed(&mut self) {
        self.generation += 1;
        self.pending.clear();
    }
}

fn output_window_attributes(monitor: &MonitorHandle) -> winit::window::WindowAttributes {
    // Hidden until it is in place, so it never flashes up somewhere else.
    let attributes = Window::default_attributes()
        .with_title("OpenPresenter")
        .with_visible(false);
    if cfg!(target_os = "macos") {
        // Placed and sized by `macos::cover_display`.
        attributes.with_decorations(false).with_resizable(false)
    } else {
        attributes.with_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone()))))
    }
}
