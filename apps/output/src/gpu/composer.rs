//! Putting several images together into one.

use crate::gpu::device::Gpu;
use crate::gpu::surface::OutputSurface;
use wgpu::util::DeviceExt;

/// Draws a slide with moving elements into one image for one window
/// ([`OutputSurface::composer`], ADR-0011). Its bind groups are made once,
/// so each new frame costs one render pass (a quad per layer) and no
/// allocations, however many videos play.
pub struct Composer {
    pub(crate) view: wgpu::TextureView,
    pub(crate) format: wgpu::TextureFormat,
    /// Still images and moving pictures, bottom to top.
    layers: Vec<wgpu::BindGroup>,
}

impl Composer {
    /// The composed image (redrawn in place by [`Composer::compose`]).
    pub fn view(&self) -> wgpu::TextureView {
        self.view.clone()
    }

    /// Draws the layers again, with the moving pictures' current frames.
    pub fn compose(&self, gpu: &Gpu) {
        let pipelines = gpu.pipelines(self.format);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("compose video"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("compose video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipelines.layer);
            for layer in &self.layers {
                pass.set_bind_group(0, layer, &[]);
                pass.draw(0..6, 0..1);
            }
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

impl OutputSurface {
    /// The image being faded to (or shown, when no fade is running).
    pub fn to_image(&self) -> wgpu::TextureView {
        self.to_view.clone()
    }

    /// Freezes the current blend (at `amount`) into a new image, so a new
    /// crossfade can start smoothly from the middle of a running one.
    pub fn capture(&self, gpu: &Gpu, amount: f32) -> wgpu::TextureView {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("captured blend"),
            size: wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.write_crossfade_amount(gpu, amount);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("capture"),
            });
        self.encode(gpu, &mut encoder, &view, false);
        gpu.queue.submit([encoder.finish()]);
        view
    }

    /// Makes a composer for this window: draws `layers` (an image, where it
    /// goes in pixels, `None` for the whole window, how bright, how far
    /// it is turned clockwise in degrees, ADR-0005, and how much of it is
    /// cut off on each side, ADR-0006) bottom to top into one
    /// image of the window's size, again for every new frame of a moving
    /// picture (ADR-0011).
    pub fn composer(&self, gpu: &Gpu, layers: &[ComposerLayer<'_>]) -> Composer {
        let size = self.size();
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("slide with moving elements"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let whole = [0.0, 0.0, size.0 as f32, size.1 as f32];
        let layers = layers
            .iter()
            .map(|(view, rect, brightness, rotation, crop)| {
                let [left, top, width, height] = rect.unwrap_or(whole);
                let [left, top, right, bottom] =
                    to_clip([left, top, left + width, top + height], size);
                let params = gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("layer"),
                        contents: bytemuck::bytes_of(&[
                            left,
                            top,
                            right,
                            bottom,
                            *brightness,
                            rotation.to_radians(),
                            size.0 as f32 / size.1.max(1) as f32,
                            // Fully opaque.
                            1.0,
                            crop[0],
                            crop[1],
                            crop[2],
                            crop[3],
                        ]),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });
                gpu.overlay_bind_group(view, &params)
            })
            .collect();
        Composer {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            format: self.config.format,
            layers,
        }
    }
}

/// Converts a pixel rectangle to clip space (-1..1, y up).
/// A layer for [`OutputSurface::composer`]: the image, where it goes in
/// pixels (`None` for the whole window), how bright, and how far it is
/// turned clockwise in degrees.
pub type ComposerLayer<'a> = (&'a wgpu::TextureView, Option<[f32; 4]>, f32, f32, [f32; 4]);

pub(crate) fn to_clip(rect: [f32; 4], screen: (u32, u32)) -> [f32; 4] {
    let to_clip_x = |pixels: f32| pixels / screen.0 as f32 * 2.0 - 1.0;
    let to_clip_y = |pixels: f32| 1.0 - pixels / screen.1 as f32 * 2.0;
    [
        to_clip_x(rect[0]),
        to_clip_y(rect[1]),
        to_clip_x(rect[2]),
        to_clip_y(rect[3]),
    ]
}
