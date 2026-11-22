//! Everything that talks to the GPU: the window surface, slide textures, the
//! crossfade and the debug overlay.
//!
//! Slides arrive here already drawn (see `prerender`). The GPU only blends
//! two textures, which even old integrated graphics do easily at 60 fps.

use anyhow::{Context, anyhow};
use slide_render::RenderedSlide;
use std::sync::Arc;
use winit::window::Window;

/// Size of each uniform buffer: one `vec4<f32>`.
const PARAMS_SIZE: u64 = 16;

/// What happened when a frame was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// The frame was drawn and handed to the display.
    Presented {
        /// Time spent waiting for the display to hand over a frame buffer.
        /// With vsync this is mostly waiting for the next refresh, not
        /// work, so frame-time measurements leave it out.
        waited: std::time::Duration,
    },
    /// The surface had to be rebuilt; draw again right away.
    Retry,
    /// No frame could be drawn now (window hidden, or the GPU timed out).
    /// The window system asks for a redraw when it is visible again.
    Skipped,
}

/// The GPU device, the output window's surface, and the pipelines.
pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Format for uploaded slide images (sRGB-ness matches the surface, so
    /// pixel values reach the screen unchanged).
    slide_format: wgpu::TextureFormat,
    sampler: wgpu::Sampler,
    adapter_summary: String,

    crossfade_pipeline: wgpu::RenderPipeline,
    crossfade_layout: wgpu::BindGroupLayout,
    crossfade_params: wgpu::Buffer,
    crossfade_bind_group: wgpu::BindGroup,
    /// The two images currently being blended.
    from_view: wgpu::TextureView,
    to_view: wgpu::TextureView,
    black_view: wgpu::TextureView,

    overlay_pipeline: wgpu::RenderPipeline,
    overlay_layout: wgpu::BindGroupLayout,
    overlay_params: wgpu::Buffer,
    /// Bind group and pixel size of the current overlay label, if shown.
    overlay: Option<(wgpu::BindGroup, u32, u32)>,
}

impl Gpu {
    /// Sets up the GPU for `window`. Blocks until the device is ready.
    pub fn new(instance: &wgpu::Instance, window: Arc<Window>) -> anyhow::Result<Self> {
        let started = std::time::Instant::now();
        let size = window.inner_size();
        let surface = instance
            .create_surface(window)
            .context("could not create a drawing surface for the window")?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            // The work here is tiny. Preferring the integrated GPU avoids
            // waking a discrete GPU (and its fans) on laptops that have both.
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            apply_limit_buckets: false,
        }))
        .context("no compatible graphics adapter found")?;
        tracing::debug!(elapsed_ms = started.elapsed().as_millis(), "adapter found");
        let info = adapter.get_info();
        let adapter_summary = format!("{} ({:?})", info.name, info.backend);

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("output"),
            // The lowest common limits, so old GL-only hardware works, raised
            // to whatever the adapter supports for big displays.
            required_limits:
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .context("could not open the graphics device")?;
        tracing::debug!(elapsed_ms = started.elapsed().as_millis(), "device open");

        let capabilities = surface.get_capabilities(&adapter);
        // Prefer a non-sRGB surface: slide pixels are already sRGB-encoded, so
        // they pass straight through, and crossfades blend in sRGB like video
        // mixers do.
        let surface_format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| anyhow!("the window surface supports no formats"))?;
        let slide_format = if surface_format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let alpha_mode = if capabilities
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::Opaque)
        {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            capabilities.alpha_modes[0]
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            // Vsync: no tearing, and the GPU idles between frames.
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        tracing::debug!(
            elapsed_ms = started.elapsed().as_millis(),
            "surface configured"
        );

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("slide sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let uniform_entry = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };

        let crossfade_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crossfade"),
            entries: &[
                texture_entry(0),
                texture_entry(1),
                sampler_entry(2),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let overlay_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                uniform_entry(2, wgpu::ShaderStages::VERTEX),
            ],
        });

        let make_pipeline = |label, layout: &wgpu::BindGroupLayout, entry: &str, blend| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(&format!("{entry}_vertex")),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(&format!("{entry}_fragment")),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let crossfade_pipeline = make_pipeline("crossfade", &crossfade_layout, "crossfade", None);
        let overlay_pipeline = make_pipeline(
            "overlay",
            &overlay_layout,
            "overlay",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );

        tracing::debug!(
            elapsed_ms = started.elapsed().as_millis(),
            "pipelines built"
        );

        let make_params = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: PARAMS_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let crossfade_params = make_params("crossfade params");
        let overlay_params = make_params("overlay params");

        let black_view = upload_texture(
            &device,
            &queue,
            slide_format,
            &RenderedSlide {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            },
        );
        let crossfade_bind_group = crossfade_bind_group(
            &device,
            &crossfade_layout,
            &sampler,
            &crossfade_params,
            &black_view,
            &black_view,
        );

        Ok(Self {
            surface,
            device,
            queue,
            config,
            slide_format,
            sampler,
            adapter_summary,
            crossfade_pipeline,
            crossfade_layout,
            crossfade_params,
            crossfade_bind_group,
            from_view: black_view.clone(),
            to_view: black_view.clone(),
            black_view,
            overlay_pipeline,
            overlay_layout,
            overlay_params,
            overlay: None,
        })
    }

    /// The graphics adapter and API in use, for logging.
    pub fn adapter_summary(&self) -> &str {
        &self.adapter_summary
    }

    /// Current drawing size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Matches the surface to a new window size. Zero sizes (minimized) are
    /// ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.size() {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// A plain black image.
    pub fn black(&self) -> wgpu::TextureView {
        self.black_view.clone()
    }

    /// Copies a drawn slide to the GPU.
    pub fn upload(&self, image: &RenderedSlide) -> wgpu::TextureView {
        upload_texture(&self.device, &self.queue, self.slide_format, image)
    }

    /// Chooses the two images to blend between.
    pub fn set_images(&mut self, from: wgpu::TextureView, to: wgpu::TextureView) {
        self.crossfade_bind_group = crossfade_bind_group(
            &self.device,
            &self.crossfade_layout,
            &self.sampler,
            &self.crossfade_params,
            &from,
            &to,
        );
        self.from_view = from;
        self.to_view = to;
    }

    /// The image being faded to (or shown, when no fade is running).
    pub fn to_image(&self) -> wgpu::TextureView {
        self.to_view.clone()
    }

    /// Freezes the current blend (at `amount`) into a new image, so a new
    /// crossfade can start smoothly from the middle of a running one.
    pub fn capture(&self, amount: f32) -> wgpu::TextureView {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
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
        self.write_crossfade_amount(amount);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("capture"),
            });
        self.encode_crossfade(&mut encoder, &view, false);
        self.queue.submit([encoder.finish()]);
        view
    }

    /// Shows `label` in the top-left corner, or hides the overlay with `None`.
    pub fn set_overlay(&mut self, label: Option<&RenderedSlide>) {
        self.overlay = label.map(|label| {
            let view = upload_texture(&self.device, &self.queue, self.slide_format, label);
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("overlay"),
                layout: &self.overlay_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.overlay_params.as_entire_binding(),
                    },
                ],
            });
            (bind_group, label.width, label.height)
        });
    }

    /// Draws one frame: the crossfade at `amount` (0 = from, 1 = to), plus
    /// the overlay if set, then presents it.
    pub fn draw(&mut self, amount: f32) -> FrameOutcome {
        let acquire_started = std::time::Instant::now();
        let acquired = self.surface.get_current_texture();
        let waited = acquire_started.elapsed();
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Still usable; reconfigure afterwards for the next frame.
                self.surface.configure(&self.device, &self.config);
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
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

        self.write_crossfade_amount(amount);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        self.encode_crossfade(&mut encoder, &target, true);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        FrameOutcome::Presented { waited }
    }

    fn write_crossfade_amount(&self, amount: f32) {
        self.queue.write_buffer(
            &self.crossfade_params,
            0,
            bytemuck::bytes_of(&[amount.clamp(0.0, 1.0), 0.0, 0.0, 0.0]),
        );
    }

    /// Records the crossfade (and optionally the overlay) into `target`.
    fn encode_crossfade(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        with_overlay: bool,
    ) {
        if with_overlay && let Some((_, width, height)) = &self.overlay {
            self.queue.write_buffer(
                &self.overlay_params,
                0,
                bytemuck::bytes_of(&overlay_rect(*width, *height, self.size())),
            );
        }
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
        pass.set_pipeline(&self.crossfade_pipeline);
        pass.set_bind_group(0, &self.crossfade_bind_group, &[]);
        pass.draw(0..3, 0..1);

        if with_overlay && let Some((bind_group, _, _)) = &self.overlay {
            pass.set_pipeline(&self.overlay_pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

/// Clip-space rectangle (left, top, right, bottom) that puts a `width` x
/// `height` pixel label near the top-left corner of the screen.
fn overlay_rect(width: u32, height: u32, screen: (u32, u32)) -> [f32; 4] {
    const MARGIN: f32 = 12.0;
    let to_clip_x = |pixels: f32| pixels / screen.0 as f32 * 2.0 - 1.0;
    let to_clip_y = |pixels: f32| 1.0 - pixels / screen.1 as f32 * 2.0;
    [
        to_clip_x(MARGIN),
        to_clip_y(MARGIN),
        to_clip_x(MARGIN + width as f32),
        to_clip_y(MARGIN + height as f32),
    ]
}

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    image: &RenderedSlide,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: image.width,
        height: image.height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("slide"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &image.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.width * 4),
            rows_per_image: Some(image.height),
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn crossfade_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    params: &wgpu::Buffer,
    from: &wgpu::TextureView,
    to: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("crossfade"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(from),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(to),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: params.as_entire_binding(),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_rect_is_in_the_top_left_corner() {
        let [left, top, right, bottom] = overlay_rect(100, 20, (1000, 500));
        assert!(left > -1.0 && left < -0.95);
        assert!(top < 1.0 && top > 0.9);
        assert!(
            (right - left - 0.2).abs() < 1e-6,
            "100 of 1000 px = 0.2 clip units"
        );
        assert!(
            (top - bottom - 0.08).abs() < 1e-6,
            "20 of 500 px = 0.08 clip units"
        );
    }
}
