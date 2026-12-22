//! A pop-out preview window: what a display shows, with rounded corners,
//! on the operator's backdrop, under a row with the display's name. The display draws its picture into this
//! window's mirror texture in the same pass as its own frame, so the
//! preview shows exactly what the screen does.

use crate::gpu::device::Gpu;
use crate::gpu::preview_header::{HEADER_HEIGHT, PreviewHeader};
use crate::gpu::surface::FrameOutcome;
use crate::gpu::window_surface::{Frame, WindowSurface};
use protocol::PreviewLook;
use slide_render::RenderedSlide;
use std::sync::Arc;
use winit::window::Window;

/// The most backdrop colors the shader takes.
const MAX_STOPS: usize = 8;
/// Bytes in the shader's parameters: three `vec4`s, then the stops.
const PARAMS_SIZE: u64 = 16 * (3 + MAX_STOPS as u64);
/// Space around the picture, in points.
const MARGIN: f32 = 20.0;
/// The picture's corner radius, in points (the operator's `Theme.radius`).
const RADIUS: f32 = 8.0;
/// How far its shadow spreads, in points.
const SHADOW: f32 = 18.0;

/// A pop-out preview window and what it draws.
pub(crate) struct PreviewSurface {
    window: Arc<Window>,
    target: WindowSurface,
    pipeline: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// The display's picture at the size shown here, once it has drawn.
    mirror: Option<Mirror>,
    look: PreviewLook,
    /// The display's name and frame times.
    header: PreviewHeader,
}

struct Mirror {
    view: wgpu::TextureView,
    size: (u32, u32),
    format: wgpu::TextureFormat,
}

impl PreviewSurface {
    /// Sets up drawing in `window`. `frame_ready` is called on another
    /// thread each time a frame buffer asked for has arrived.
    pub(crate) fn new(
        gpu: &mut Gpu,
        window: Arc<Window>,
        look: PreviewLook,
        frame_ready: impl Fn() + Send + 'static,
    ) -> anyhow::Result<Self> {
        let target = gpu.create_window_surface(window.clone(), frame_ready)?;
        // Built when a preview opens, not at startup.
        let shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("preview"),
                source: wgpu::ShaderSource::Wgsl(include_str!("preview.wgsl").into()),
            });
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("preview"),
                bind_group_layouts: &[Some(&gpu.overlay_layout)],
                immediate_size: 0,
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("preview"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("preview_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("preview_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target.config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        let params = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("preview params"),
            size: PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = gpu.overlay_bind_group(&gpu.black_view, &params);
        let mut header = PreviewHeader::new(gpu, target.config.format);
        header.set_colors(look.text, look.muted_text);
        Ok(Self {
            window,
            target,
            pipeline,
            params,
            bind_group,
            mirror: None,
            look,
            header,
        })
    }

    /// The preview's window.
    pub(crate) fn window(&self) -> &Arc<Window> {
        &self.window
    }

    /// Matches a new window size. Returns false if nothing changed.
    pub(crate) fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) -> bool {
        self.target.resize(gpu, width, height)
    }

    /// Changes the colors: the operator's theme.
    pub(crate) fn set_look(&mut self, look: PreviewLook) {
        self.header.set_colors(look.text, look.muted_text);
        self.look = look;
    }

    /// The display's name at the top, drawn white by the label renderer.
    pub(crate) fn set_title(&mut self, gpu: &Gpu, image: &RenderedSlide) {
        self.header.set_title(gpu, image);
    }

    /// The frame times beside it, drawn white by the label renderer.
    pub(crate) fn set_info(&mut self, gpu: &Gpu, image: &RenderedSlide) {
        self.header.set_info(gpu, image);
    }

    /// Asks for a frame buffer, to draw once it arrives.
    pub(crate) fn want_frame(&self) {
        self.target.want_frame();
    }

    /// The frame buffer asked for, if it has arrived.
    pub(crate) fn take_frame(&self) -> Option<Frame> {
        self.target.take_frame()
    }

    /// Where the display of `display_size` draws its picture for this
    /// preview, in its own surface's `format`. Made again when the window's
    /// size changes.
    pub(crate) fn mirror(
        &mut self,
        gpu: &Gpu,
        display_size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        let [_, _, width, height] = self.picture_rect(display_size);
        let size = (
            (width.round() as u32).max(1),
            (height.round() as u32).max(1),
        );
        if let Some(mirror) = &self.mirror
            && mirror.size == size
            && mirror.format == format
        {
            return mirror.view.clone();
        }
        let view = gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("preview mirror"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = gpu.overlay_bind_group(&view, &self.params);
        self.mirror = Some(Mirror {
            view: view.clone(),
            size,
            format,
        });
        view
    }

    /// Draws the backdrop and the display's latest picture into `frame`.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        frame: Frame,
        display_size: (u32, u32),
    ) -> FrameOutcome {
        let frame = match self.target.open(gpu, frame) {
            Ok(frame) => frame,
            Err(outcome) => return outcome,
        };
        let params = self.params(display_size);
        gpu.queue
            .write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        let scale = self.window.scale_factor() as f32;
        self.header.prepare(
            gpu,
            self.target.size(),
            scale,
            self.target.config.format.is_srgb(),
        );
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("preview"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("preview"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Every pixel is drawn.
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
            self.header.draw(&mut pass);
        }
        self.target.present(gpu, frame, encoder)
    }

    fn picture_rect(&self, display_size: (u32, u32)) -> [f32; 4] {
        let scale = self.window.scale_factor() as f32;
        picture_rect(
            self.target.size(),
            display_size,
            MARGIN * scale,
            HEADER_HEIGHT * scale,
        )
    }

    /// The shader's parameters (see `preview.wgsl`).
    fn params(&self, display_size: (u32, u32)) -> [[f32; 4]; 3 + MAX_STOPS] {
        let scale = self.window.scale_factor() as f32;
        let (width, height) = self.target.size();
        let srgb = if self.target.config.format.is_srgb() {
            1.0
        } else {
            0.0
        };
        let backdrop = &self.look.backdrop;
        let stops = &backdrop.stops[..backdrop.stops.len().min(MAX_STOPS)];
        let angle = f32::from(backdrop.angle).to_radians();
        let mut params = [[0.0; 4]; 3 + MAX_STOPS];
        params[0] = [width as f32, height as f32, srgb, RADIUS * scale];
        params[1] = self.picture_rect(display_size);
        params[2] = [
            SHADOW * scale,
            stops.len().max(1) as f32,
            angle.sin(),
            -angle.cos(),
        ];
        for (slot, stop) in params[3..].iter_mut().zip(stops) {
            let [red, green, blue] = stop.color.map(|channel| f32::from(channel) / 255.0);
            *slot = [red, green, blue, f32::from(stop.percent) / 100.0];
        }
        params
    }
}

/// Where the picture goes in a window of `window` pixels: the display's
/// shape, as big as fits below a row `top` pixels high and inside
/// `margin` on the other sides, in the middle of that room. Left, top,
/// width and height, in pixels.
pub(crate) fn picture_rect(
    window: (u32, u32),
    display: (u32, u32),
    margin: f32,
    top: f32,
) -> [f32; 4] {
    let room_width = (window.0 as f32 - 2.0 * margin).max(1.0);
    let room_height = (window.1 as f32 - top - margin).max(1.0);
    let aspect = display.0.max(1) as f32 / display.1.max(1) as f32;
    let (width, height) = if room_width / room_height > aspect {
        (room_height * aspect, room_height)
    } else {
        (room_width, room_width / aspect)
    };
    [
        (window.0 as f32 - width) / 2.0,
        top + (room_height - height) / 2.0,
        width,
        height,
    ]
}

#[cfg(test)]
#[path = "../../tests/unit/gpu/preview.rs"]
mod tests;
