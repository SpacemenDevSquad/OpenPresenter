//! A window's drawing surface, with the thread that fetches its frame
//! buffers (ADR-0002). Used by displays and pop-out previews alike.

use crate::gpu::device::Gpu;
use crate::gpu::presenter::FrameGate;
use crate::gpu::surface::FrameOutcome;
use std::sync::Arc;

/// A frame buffer fetched for a window, to draw into.
pub struct Frame(pub(crate) wgpu::CurrentSurfaceTexture);

/// A frame buffer ready to draw into, from [`WindowSurface::open`].
pub(crate) struct OpenFrame {
    pub(crate) texture: wgpu::SurfaceTexture,
    pub(crate) view: wgpu::TextureView,
    /// Still usable, but the surface is reconfigured after presenting.
    suboptimal: bool,
}

/// A window's surface: how it is set up, and its frame thread.
pub(crate) struct WindowSurface {
    /// Fetches the next frame buffer off the window thread, so each window
    /// keeps its own display's refresh rate.
    ///
    /// First, so it is dropped first: its thread stops and lets go of the
    /// surface before `surface` below does. The surface holds the window,
    /// and on macOS a window let go of on another thread waits for the
    /// window thread, which would be waiting for that thread to stop.
    frames: FrameGate<Frame>,
    /// Shared with the thread that waits for its frames.
    pub(crate) surface: Arc<wgpu::Surface<'static>>,
    pub(crate) config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    /// Configures `surface` and starts its frame thread. `frame_ready` is
    /// called on that thread each time a frame buffer asked for has arrived.
    pub(crate) fn new(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        frame_ready: impl Fn() + Send + 'static,
    ) -> anyhow::Result<Self> {
        surface.configure(&gpu.device, &config);
        let surface = Arc::new(surface);
        let fetching = surface.clone();
        let frames = FrameGate::spawn(move || Frame(fetching.get_current_texture()), frame_ready)
            .map_err(|error| {
            anyhow::anyhow!("could not start a window's frame thread: {error}")
        })?;
        Ok(Self {
            frames,
            surface,
            config,
        })
    }

    /// Drawing size in pixels.
    pub(crate) fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Matches a new window size. Returns false if nothing changed. Zero
    /// sizes (minimized) are ignored.
    pub(crate) fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 || (width, height) == self.size() {
            return false;
        }
        self.config.width = width;
        self.config.height = height;
        self.reconfigure(gpu);
        true
    }

    /// Applies the configuration, with no frame out.
    fn reconfigure(&self, gpu: &Gpu) {
        self.frames
            .pause(|| self.surface.configure(&gpu.device, &self.config));
    }

    /// Asks for a frame buffer; [`WindowSurface::take_frame`] has it once
    /// the display is ready for another frame.
    pub(crate) fn want_frame(&self) {
        self.frames.want();
    }

    /// The frame buffer fetched after [`WindowSurface::want_frame`], if it
    /// has arrived.
    pub(crate) fn take_frame(&self) -> Option<Frame> {
        self.frames.take()
    }

    /// Readies a fetched frame buffer for drawing, or says why it can't be.
    pub(crate) fn open(&self, gpu: &Gpu, frame: Frame) -> Result<OpenFrame, FrameOutcome> {
        let (texture, suboptimal) = match frame.0 {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.reconfigure(gpu);
                return Err(FrameOutcome::Retry);
            }
            other => {
                tracing::debug!(?other, "skipping frame");
                return Err(FrameOutcome::Skipped);
            }
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        Ok(OpenFrame {
            texture,
            view,
            suboptimal,
        })
    }

    /// The surface's pixel format.
    pub(crate) fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Fills a fetched frame buffer with one color and shows it, as for
    /// the red ring's strips.
    pub(crate) fn fill(&self, gpu: &Gpu, frame: Frame, color: wgpu::Color) -> FrameOutcome {
        let frame = match self.open(gpu, frame) {
            Ok(frame) => frame,
            Err(outcome) => return outcome,
        };
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fill"),
            });
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fill"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &frame.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.present(gpu, frame, encoder)
    }

    /// Submits what was drawn into `frame` and shows it.
    pub(crate) fn present(
        &self,
        gpu: &Gpu,
        frame: OpenFrame,
        encoder: wgpu::CommandEncoder,
    ) -> FrameOutcome {
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame.texture);
        if frame.suboptimal {
            self.reconfigure(gpu);
        }
        FrameOutcome::Presented
    }
}
