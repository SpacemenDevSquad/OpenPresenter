//! Everything that talks to the GPU: one shared device, one surface per
//! output window, slide textures, the crossfade and corner badges (the
//! debug overlay and the ✕ that removes a display).
//!
//! Slides arrive here already drawn (see `prerender`). The GPU only blends
//! two textures per window, which even old integrated graphics do easily at
//! 60 fps.
//!
//! - [`Gpu`] is shared: device, queue, pipelines, uploaded slide textures.
//! - [`OutputSurface`] belongs to one window: its surface and what it is
//!   currently blending.

use anyhow::{Context, anyhow};
use slide_render::RenderedSlide;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;
use winit::window::Window;

/// Size of each uniform buffer: three `vec4<f32>` (the overlay's
/// rectangle, brightness and crop; the crossfade uses the first).
const PARAMS_SIZE: u64 = 48;

/// What happened when a frame was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// The frame was drawn and handed to the display.
    Presented {
        /// Time spent waiting for the display to hand over a frame buffer.
        /// With vsync this is mostly waiting for the next refresh, not
        /// work, so frame-time measurements leave it out.
        waited: Duration,
    },
    /// The surface had to be rebuilt; draw again right away.
    Retry,
    /// No frame could be drawn now (window hidden, or the GPU timed out).
    /// The window system asks for a redraw when it is visible again.
    Skipped,
}

/// Render pipelines for one surface format.
struct Pipelines {
    format: wgpu::TextureFormat,
    crossfade: wgpu::RenderPipeline,
    overlay: wgpu::RenderPipeline,
    /// A slide's layers and its video, as they are (ADR-0037).
    layer: wgpu::RenderPipeline,
}

/// The shared GPU device and everything that doesn't belong to one window.
pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_summary: String,
    /// Format for uploaded slide images. Its sRGB-ness matches the first
    /// surface's, so pixel values reach the screen unchanged.
    slide_format: wgpu::TextureFormat,
    shader: wgpu::ShaderModule,
    sampler: wgpu::Sampler,
    crossfade_layout: wgpu::BindGroupLayout,
    overlay_layout: wgpu::BindGroupLayout,
    /// One set per surface format in use (almost always just one).
    pipelines: Vec<Pipelines>,
    black_view: wgpu::TextureView,
}

impl Gpu {
    /// Opens the GPU device, choosing an adapter that can draw to `window`,
    /// and returns it with `window`'s surface. Blocks until the device is
    /// ready.
    pub fn new(
        instance: wgpu::Instance,
        window: Arc<Window>,
    ) -> anyhow::Result<(Self, OutputSurface)> {
        let started = Instant::now();
        let surface = instance
            .create_surface(window.clone())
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

        let first_format = choose_format(&surface.get_capabilities(&adapter), None)?;
        let slide_format = if first_format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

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
                uniform_entry(2, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
            ],
        });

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

        let mut gpu = Self {
            instance,
            adapter,
            device,
            queue,
            adapter_summary,
            slide_format,
            shader,
            sampler,
            crossfade_layout,
            overlay_layout,
            pipelines: Vec::new(),
            black_view,
        };
        let output = gpu.configure_surface(surface, window)?;
        tracing::debug!(elapsed_ms = started.elapsed().as_millis(), "graphics ready");
        Ok((gpu, output))
    }

    /// Creates the surface for another output window on the same device.
    pub fn create_surface(&mut self, window: Arc<Window>) -> anyhow::Result<OutputSurface> {
        let surface = self
            .instance
            .create_surface(window.clone())
            .context("could not create a drawing surface for the window")?;
        if !self.adapter.is_surface_supported(&surface) {
            anyhow::bail!(
                "the graphics adapter {} can't draw to this display",
                self.adapter_summary
            );
        }
        self.configure_surface(surface, window)
    }

    fn configure_surface(
        &mut self,
        surface: wgpu::Surface<'static>,
        window: Arc<Window>,
    ) -> anyhow::Result<OutputSurface> {
        let capabilities = surface.get_capabilities(&self.adapter);
        let format = choose_format(&capabilities, Some(self.slide_format.is_srgb()))?;
        let alpha_mode = if capabilities
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::Opaque)
        {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            capabilities.alpha_modes[0]
        };
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            // Vsync: no tearing, and the GPU idles between frames.
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&self.device, &config);
        self.ensure_pipelines(format);

        let make_params = |label| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: PARAMS_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let crossfade_params = make_params("crossfade params");
        let badges = [
            Badge {
                params: make_params("top-left badge params"),
                shown: None,
            },
            Badge {
                params: make_params("top-right badge params"),
                shown: None,
            },
        ];
        let bind_group =
            self.crossfade_bind_group(&crossfade_params, &self.black_view, &self.black_view);

        Ok(OutputSurface {
            window,
            surface,
            config,
            crossfade_params,
            bind_group,
            from_view: self.black_view.clone(),
            to_view: self.black_view.clone(),
            blending: false,
            badges,
            props: Vec::new(),
        })
    }

    /// Builds the pipelines for `format` unless they exist already.
    fn ensure_pipelines(&mut self, format: wgpu::TextureFormat) {
        if self
            .pipelines
            .iter()
            .any(|pipelines| pipelines.format == format)
        {
            return;
        }
        let make_pipeline = |label, layout: &wgpu::BindGroupLayout, entry: &str, blend| {
            let pipeline_layout =
                self.device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: &[Some(layout)],
                        immediate_size: 0,
                    });
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &self.shader,
                        entry_point: Some(&format!("{entry}_vertex")),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &self.shader,
                        entry_point: Some(&format!("{entry}_fragment")),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
        };
        let crossfade = make_pipeline("crossfade", &self.crossfade_layout, "crossfade", None);
        let overlay = make_pipeline(
            "overlay",
            &self.overlay_layout,
            "overlay",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let layer = make_pipeline(
            "layer",
            &self.overlay_layout,
            "layer",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        self.pipelines.push(Pipelines {
            format,
            crossfade,
            overlay,
            layer,
        });
    }

    fn pipelines(&self, format: wgpu::TextureFormat) -> &Pipelines {
        self.pipelines
            .iter()
            .find(|pipelines| pipelines.format == format)
            .expect("pipelines are built when each surface is configured")
    }

    /// The graphics adapter and API in use, for logging.
    pub fn adapter_summary(&self) -> &str {
        &self.adapter_summary
    }

    /// A plain black image.
    pub fn black(&self) -> wgpu::TextureView {
        self.black_view.clone()
    }

    /// A plain image of one color (premultiplied RGBA).
    pub fn solid(&self, rgba: [u8; 4]) -> wgpu::TextureView {
        self.upload(&RenderedSlide {
            width: 1,
            height: 1,
            rgba: rgba.to_vec(),
        })
    }

    /// Copies a drawn slide to the GPU.
    pub fn upload(&self, image: &RenderedSlide) -> wgpu::TextureView {
        upload_texture(&self.device, &self.queue, self.slide_format, image)
    }

    /// A texture for a playing video's frames (ADR-0037), shared by every
    /// output showing it. Fully transparent until the first frame arrives,
    /// so the video's background shows through.
    pub fn video_texture(&self, width: u32, height: u32) -> VideoTexture {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("video frame"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.slide_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        VideoTexture {
            texture,
            view,
            width: width.max(1),
            height: height.max(1),
        }
    }

    /// Copies a decoded frame (RGBA, `stride` bytes per row) into `video`.
    /// Frames of another size are skipped.
    pub fn write_video_frame(
        &self,
        video: &VideoTexture,
        width: u32,
        height: u32,
        stride: u32,
        rgba: &[u8],
    ) {
        if (width, height) != (video.width, video.height) {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &video.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// A bind group drawing `view` with the overlay pipeline, placed by
    /// `params`.
    fn overlay_bind_group(
        &self,
        view: &wgpu::TextureView,
        params: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &self.overlay_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }

    fn crossfade_bind_group(
        &self,
        params: &wgpu::Buffer,
        from: &wgpu::TextureView,
        to: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crossfade"),
            layout: &self.crossfade_layout,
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
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }
}

/// A playing video's frames on the GPU ([`Gpu::video_texture`]).
pub struct VideoTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

impl VideoTexture {
    /// Its size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The texture, to draw from.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }
}

/// Draws a slide with moving elements into one image for one window
/// ([`OutputSurface::composer`], ADR-0053). Its bind groups are made once,
/// so each new frame costs one render pass (a quad per layer) and no
/// allocations, however many videos play.
pub struct Composer {
    view: wgpu::TextureView,
    format: wgpu::TextureFormat,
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

/// A corner of an output window where a small image (a "badge") can be
/// drawn over the slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// The `--debug` frame times.
    TopLeft,
    /// The ✕ that removes a display (ADR-0007).
    TopRight,
}

/// Space between a badge and the window's edges, in pixels.
const BADGE_MARGIN: f32 = 12.0;

/// A badge's uniform buffer, and its image while shown.
struct Badge {
    params: wgpu::Buffer,
    /// Bind group and pixel size of the image, if shown.
    shown: Option<(wgpu::BindGroup, u32, u32)>,
}

/// One output window's surface and what it is blending.
pub struct OutputSurface {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    crossfade_params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// The two images currently being blended.
    from_view: wgpu::TextureView,
    to_view: wgpu::TextureView,
    /// True while `from_view` may differ from `to_view`.
    blending: bool,
    /// Indexed by [`Corner`].
    badges: [Badge; 2],
    /// Props over the picture (ADR-0069), bottom to top: which (prop and
    /// version), drawn with what.
    props: Vec<PropLayer>,
}

/// A prop over an output's picture (ADR-0069).
struct PropLayer {
    key: (i64, u64),
    params: wgpu::Buffer,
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
        self.surface.configure(&gpu.device, &self.config);
        true
    }

    /// Chooses the two images to blend between.
    pub fn set_images(&mut self, gpu: &Gpu, from: wgpu::TextureView, to: wgpu::TextureView) {
        self.bind_group = gpu.crossfade_bind_group(&self.crossfade_params, &from, &to);
        self.from_view = from;
        self.to_view = to;
        self.blending = true;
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
    /// it is turned clockwise in degrees, ADR-0060, and how much of it is
    /// cut off on each side, ADR-0077) bottom to top into one
    /// image of the window's size, again for every new frame of a moving
    /// picture (ADR-0037, ADR-0053).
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

    /// The props to draw over the picture (ADR-0069), bottom to top: each
    /// with its key (prop and version), image and opacity. The layers are
    /// rebuilt only when the props or their images change; the opacities
    /// every frame.
    pub fn set_props(&mut self, gpu: &Gpu, props: &[((i64, u64), &wgpu::TextureView, f32)]) {
        let keys_match = self.props.len() == props.len()
            && self
                .props
                .iter()
                .zip(props)
                .all(|(layer, (key, _, _))| layer.key == *key);
        if !keys_match {
            self.props = props
                .iter()
                .map(|(key, view, _)| {
                    let params = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("prop"),
                        size: PARAMS_SIZE,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    let bind_group = gpu.overlay_bind_group(view, &params);
                    PropLayer {
                        key: *key,
                        params,
                        bind_group,
                    }
                })
                .collect();
        }
        let size = self.size();
        let [left, top, right, bottom] = to_clip([0.0, 0.0, size.0 as f32, size.1 as f32], size);
        for (layer, (_, _, opacity)) in self.props.iter().zip(props) {
            gpu.queue.write_buffer(
                &layer.params,
                0,
                bytemuck::bytes_of(&[left, top, right, bottom, 1.0, 0.0, 1.0, *opacity]),
            );
        }
    }

    /// Shows `label` in a corner, or hides that corner's badge with `None`.
    pub fn set_badge(&mut self, gpu: &Gpu, corner: Corner, label: Option<&RenderedSlide>) {
        let params = &self.badges[corner as usize].params;
        self.badges[corner as usize].shown = label.map(|label| {
            let view = gpu.upload(label);
            (
                gpu.overlay_bind_group(&view, params),
                label.width,
                label.height,
            )
        });
    }

    /// Draws one frame: the crossfade at `amount` (0 = from, 1 = to), plus
    /// the overlay if set, then presents it.
    pub fn draw(&mut self, gpu: &Gpu, amount: f32) -> FrameOutcome {
        let acquire_started = Instant::now();
        let acquired = self.surface.get_current_texture();
        let waited = acquire_started.elapsed();
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Still usable; reconfigure afterwards for the next frame.
                self.surface.configure(&gpu.device, &self.config);
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&gpu.device, &self.config);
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
        self.encode(gpu, &mut encoder, &target, true);
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);
        FrameOutcome::Presented { waited }
    }

    fn write_crossfade_amount(&self, gpu: &Gpu, amount: f32) {
        gpu.queue.write_buffer(
            &self.crossfade_params,
            0,
            bytemuck::bytes_of(&[amount.clamp(0.0, 1.0), 0.0, 0.0, 0.0]),
        );
    }

    /// Where a corner's badge is, in window pixels (left, top, right,
    /// bottom), if it's shown. Used to tell whether a click hit it.
    pub fn badge_rect(&self, corner: Corner) -> Option<[f32; 4]> {
        self.badges[corner as usize]
            .shown
            .as_ref()
            .map(|(_, width, height)| badge_pixels(corner, *width, *height, self.size()))
    }

    /// Records the crossfade (and optionally the badges) into `target`.
    fn encode(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        with_badges: bool,
    ) {
        if with_badges {
            for corner in [Corner::TopLeft, Corner::TopRight] {
                if let Some(rect) = self.badge_rect(corner) {
                    gpu.queue.write_buffer(
                        &self.badges[corner as usize].params,
                        0,
                        bytemuck::bytes_of(&to_clip(rect, self.size())),
                    );
                }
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

        // Props over the picture (ADR-0069). Not in a frozen frame (for the
        // start of a crossfade): they are drawn over it every frame anyway.
        if with_badges {
            for prop in &self.props {
                pass.set_pipeline(&pipelines.layer);
                pass.set_bind_group(0, &prop.bind_group, &[]);
                pass.draw(0..6, 0..1);
            }
        }

        if with_badges {
            for badge in &self.badges {
                if let Some((bind_group, _, _)) = &badge.shown {
                    pass.set_pipeline(&pipelines.overlay);
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.draw(0..6, 0..1);
                }
            }
        }
    }
}

/// Picks a surface format. Prefers a non-sRGB format: slide pixels are
/// already sRGB-encoded, so they pass straight through, and crossfades blend
/// in sRGB like video mixers do. With `match_srgb`, prefers formats whose
/// sRGB-ness matches the slide textures already in use.
fn choose_format(
    capabilities: &wgpu::SurfaceCapabilities,
    match_srgb: Option<bool>,
) -> anyhow::Result<wgpu::TextureFormat> {
    let wanted_srgb = match_srgb.unwrap_or(false);
    capabilities
        .formats
        .iter()
        .copied()
        .find(|format| format.is_srgb() == wanted_srgb)
        .or_else(|| capabilities.formats.first().copied())
        .ok_or_else(|| anyhow!("the window surface supports no formats"))
}

/// Pixel rectangle (left, top, right, bottom) of a `width` x `height`
/// badge in `corner` of a window of size `screen`.
fn badge_pixels(corner: Corner, width: u32, height: u32, screen: (u32, u32)) -> [f32; 4] {
    let (width, height) = (width as f32, height as f32);
    let left = match corner {
        Corner::TopLeft => BADGE_MARGIN,
        Corner::TopRight => screen.0 as f32 - BADGE_MARGIN - width,
    };
    [left, BADGE_MARGIN, left + width, BADGE_MARGIN + height]
}

/// Converts a pixel rectangle to clip space (-1..1, y up).
/// A layer for [`OutputSurface::composer`]: the image, where it goes in
/// pixels (`None` for the whole window), how bright, and how far it is
/// turned clockwise in degrees.
pub type ComposerLayer<'a> = (&'a wgpu::TextureView, Option<[f32; 4]>, f32, f32, [f32; 4]);

fn to_clip(rect: [f32; 4], screen: (u32, u32)) -> [f32; 4] {
    let to_clip_x = |pixels: f32| pixels / screen.0 as f32 * 2.0 - 1.0;
    let to_clip_y = |pixels: f32| 1.0 - pixels / screen.1 as f32 * 2.0;
    [
        to_clip_x(rect[0]),
        to_clip_y(rect[1]),
        to_clip_x(rect[2]),
        to_clip_y(rect[3]),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_sit_in_their_corners() {
        assert_eq!(
            badge_pixels(Corner::TopRight, 40, 30, (1000, 500)),
            [948.0, 12.0, 988.0, 42.0]
        );
        let [left, top, right, bottom] = to_clip(
            badge_pixels(Corner::TopLeft, 100, 20, (1000, 500)),
            (1000, 500),
        );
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
