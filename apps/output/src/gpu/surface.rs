//! Drawing on one display.

use crate::gpu::badge::{Badge, Corner};
use crate::gpu::composer::to_clip;
use crate::gpu::device::Gpu;
use crate::gpu::pipelines::PARAMS_SIZE;
use crate::gpu::presenter::FrameGate;
use std::sync::Arc;
use winit::window::Window;

/// What happened when a frame was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// The frame was drawn and handed to the display.
    Presented,
    /// The surface had to be rebuilt; draw again right away.
    Retry,
    /// No frame could be drawn now (window hidden, or the GPU timed out).
    /// The window system asks for a redraw when it is visible again.
    Skipped,
}

/// One output window's surface and what it is blending.
pub struct OutputSurface {
    pub(crate) window: Arc<Window>,
    /// Shared with the thread that waits for its frames.
    pub(crate) surface: Arc<wgpu::Surface<'static>>,
    pub(crate) config: wgpu::SurfaceConfiguration,
    /// Fetches the next frame buffer off the window thread, so each display
    /// keeps its own refresh rate (ADR-0002).
    pub(crate) frames: FrameGate<Frame>,
    pub(crate) crossfade_params: wgpu::Buffer,
    pub(crate) bind_group: wgpu::BindGroup,
    /// The two images currently being blended.
    pub(crate) from_view: wgpu::TextureView,
    pub(crate) to_view: wgpu::TextureView,
    /// True while `from_view` may differ from `to_view`.
    pub(crate) blending: bool,
    /// How the two images give way (the shader's kind and direction
    /// numbers, ADR-0002): a fade until [`OutputSurface::set_style`].
    pub(crate) style: [f32; 2],
    /// Indexed by [`Corner`].
    pub(crate) badges: [Badge; 2],
    /// Props over the picture (ADR-0014), bottom to top: which (prop and
    /// version), drawn with what.
    pub(crate) props: Vec<PropLayer>,
}

/// A frame buffer fetched for an output window, to draw into.
pub struct Frame(pub(crate) wgpu::CurrentSurfaceTexture);

/// A prop to draw over an output's picture this frame (ADR-0014).
pub struct PropDraw<'a> {
    /// Which prop, and which version of its image.
    pub key: (i64, u64),
    /// Its image, the size of the screen.
    pub view: &'a wgpu::TextureView,
    /// How far on it is: 0.0 off, 1.0 on.
    pub amount: f32,
    /// How it comes on: the shader's kind and direction numbers (see
    /// [`OutputSurface::set_style`]).
    pub style: (u8, u8),
}

/// A prop over an output's picture (ADR-0014).
pub(crate) struct PropLayer {
    pub(crate) key: (i64, u64),
    pub(crate) params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl OutputSurface {
    /// The window this surface draws into.
    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }

    /// Current drawing size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Matches the surface to a new window size. Returns false if nothing
    /// changed. Zero sizes (minimized) are ignored.
    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) -> bool {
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

    /// Asks for a frame buffer. [`OutputSurface::take_frame`] has it once
    /// the display is ready for another frame.
    pub fn want_frame(&self) {
        self.frames.want();
    }

    /// The frame buffer fetched after [`OutputSurface::want_frame`], if it
    /// has arrived.
    pub fn take_frame(&self) -> Option<Frame> {
        self.frames.take()
    }

    /// Chooses the two images to blend between, with a fade (see
    /// [`OutputSurface::set_style`]).
    pub fn set_images(&mut self, gpu: &Gpu, from: wgpu::TextureView, to: wgpu::TextureView) {
        self.bind_group = gpu.crossfade_bind_group(&self.crossfade_params, &from, &to);
        self.from_view = from;
        self.to_view = to;
        self.blending = true;
        self.style = [0.0, 0.0];
    }

    /// How the images chosen give way: the shader's kind (0 fade, 1 card,
    /// 2 wipe, 3 block, 4 push, 5 confetti) and direction (0 left, 1 right, 2 up,
    /// 3 down) numbers.
    pub fn set_style(&mut self, kind: u8, direction: u8) {
        self.style = [f32::from(kind), f32::from(direction)];
    }

    /// After a fade: blend the new image with itself, so the old one can be
    /// freed. Does nothing if already settled.
    pub fn settle(&mut self, gpu: &Gpu) {
        if self.blending {
            let image = self.to_view.clone();
            self.set_images(gpu, image.clone(), image);
            self.blending = false;
        }
    }

    /// The props to draw over the picture (ADR-0014), bottom to top: each
    /// with its key (prop and version), image, how far on it is (0.0 off,
    /// 1.0 on) and the shader's kind and direction numbers for how it
    /// comes on. The layers are rebuilt only when the props or their
    /// images change; the rest every frame.
    pub fn set_props(&mut self, gpu: &Gpu, props: &[PropDraw<'_>]) {
        let keys_match = self.props.len() == props.len()
            && self
                .props
                .iter()
                .zip(props)
                .all(|(layer, prop)| layer.key == prop.key);
        if !keys_match {
            self.props = props
                .iter()
                .map(|prop| {
                    let params = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("prop"),
                        size: PARAMS_SIZE,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    let bind_group = gpu.overlay_bind_group(prop.view, &params);
                    PropLayer {
                        key: prop.key,
                        params,
                        bind_group,
                    }
                })
                .collect();
        }
        let (width, height) = self.size();
        let aspect = width as f32 / height.max(1) as f32;
        for (layer, prop) in self.props.iter().zip(props) {
            let (kind, direction) = prop.style;
            gpu.queue.write_buffer(
                &layer.params,
                0,
                bytemuck::bytes_of(&[
                    prop.amount.clamp(0.0, 1.0),
                    f32::from(kind),
                    f32::from(direction),
                    aspect,
                ]),
            );
        }
    }

    /// Draws one frame into `frame`: the transition at `amount` (0 = from,
    /// 1 = to), plus the overlay if set, then presents it.
    pub fn draw(&mut self, gpu: &Gpu, frame: Frame, amount: f32) -> FrameOutcome {
        let (frame, suboptimal) = match frame.0 {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            // Still usable; reconfigured afterwards for the next frame.
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.reconfigure(gpu);
                return FrameOutcome::Retry;
            }
            other => {
                tracing::debug!(?other, "skipping frame");
                return FrameOutcome::Skipped;
            }
        };
        let target = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.write_crossfade_amount(gpu, amount);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        self.encode(gpu, &mut encoder, &target);
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);
        if suboptimal {
            self.reconfigure(gpu);
        }
        FrameOutcome::Presented
    }

    fn write_crossfade_amount(&self, gpu: &Gpu, amount: f32) {
        let (width, height) = self.size();
        let aspect = width as f32 / height.max(1) as f32;
        gpu.queue.write_buffer(
            &self.crossfade_params,
            0,
            bytemuck::bytes_of(&[amount.clamp(0.0, 1.0), self.style[0], self.style[1], aspect]),
        );
    }

    /// Records the crossfade, props and badges into `target`.
    fn encode(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        for corner in [Corner::TopLeft, Corner::TopRight] {
            if let Some(rect) = self.badge_rect(corner) {
                gpu.queue.write_buffer(
                    &self.badges[corner as usize].params,
                    0,
                    bytemuck::bytes_of(&to_clip(rect, self.size())),
                );
            }
        }
        let pipelines = gpu.pipelines(self.config.format);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("crossfade"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // The crossfade covers every pixel anyway. Clearing
                    // instead of loading saves reading the old frame back,
                    // which matters on tiled (mobile-style) GPUs.
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipelines.crossfade);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);

        // Props over the picture (ADR-0014).
        for prop in &self.props {
            pass.set_pipeline(&pipelines.prop);
            pass.set_bind_group(0, &prop.bind_group, &[]);
            pass.draw(0..6, 0..1);
        }

        for badge in &self.badges {
            if let Some((bind_group, _, _)) = &badge.shown {
                pass.set_pipeline(&pipelines.overlay);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..6, 0..1);
            }
        }
    }
}
