//! The graphics card, and a surface on each window.

use crate::gpu::badge::Badge;
use crate::gpu::pipelines::{PARAMS_SIZE, Pipelines};
use crate::gpu::surface::OutputSurface;
use crate::gpu::textures::upload_texture;
use crate::gpu::window_surface::WindowSurface;
use anyhow::{Context, anyhow};
use slide_render::RenderedSlide;
use std::sync::Arc;
use std::time::Instant;
use winit::window::Window;

/// The shared GPU device and everything that doesn't belong to one window.
pub struct Gpu {
    pub(crate) instance: wgpu::Instance,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) adapter_summary: String,
    /// Format for uploaded slide images. Its sRGB-ness matches the first
    /// surface's, so pixel values reach the screen unchanged.
    pub(crate) slide_format: wgpu::TextureFormat,
    pub(crate) shader: wgpu::ShaderModule,
    pub(crate) sampler: wgpu::Sampler,
    pub(crate) crossfade_layout: wgpu::BindGroupLayout,
    pub(crate) overlay_layout: wgpu::BindGroupLayout,
    /// One set per surface format in use (almost always just one).
    pub(crate) pipelines: Vec<Pipelines>,
    pub(crate) black_view: wgpu::TextureView,
    /// Converts videos' frames to RGB (ADR-0011).
    pub(crate) yuv: crate::gpu::yuv::YuvConverter,
}

impl Gpu {
    /// Opens the GPU device, choosing an adapter that can draw to `window`,
    /// and returns it with `window`'s surface. Blocks until the device is
    /// ready.
    pub fn new(
        instance: wgpu::Instance,
        window: Arc<Window>,
        frame_ready: impl Fn() + Send + 'static,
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

        // One module: props use the main shader's bindings and confetti.
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("shader.wgsl"), include_str!("prop.wgsl")).into(),
            ),
        });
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

        let yuv = crate::gpu::yuv::YuvConverter::new(&device, slide_format);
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
            yuv,
        };
        let target = gpu.configure_surface(surface, &window, frame_ready)?;
        let output = gpu.output_surface(window, target);
        tracing::debug!(elapsed_ms = started.elapsed().as_millis(), "graphics ready");
        Ok((gpu, output))
    }

    /// Creates the surface for another output window on the same device.
    /// `frame_ready` is called, on another thread, each time a frame buffer
    /// asked for with [`OutputSurface::want_frame`] has arrived.
    pub fn create_surface(
        &mut self,
        window: Arc<Window>,
        frame_ready: impl Fn() + Send + 'static,
    ) -> anyhow::Result<OutputSurface> {
        let target = self.create_window_surface(window.clone(), frame_ready)?;
        Ok(self.output_surface(window, target))
    }

    /// A configured surface for any window on the same device, such as a
    /// pop-out preview. `frame_ready` is as for [`Gpu::create_surface`].
    pub(crate) fn create_window_surface(
        &mut self,
        window: Arc<Window>,
        frame_ready: impl Fn() + Send + 'static,
    ) -> anyhow::Result<WindowSurface> {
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
        self.configure_surface(surface, &window, frame_ready)
    }

    fn configure_surface(
        &mut self,
        surface: wgpu::Surface<'static>,
        window: &Window,
        frame_ready: impl Fn() + Send + 'static,
    ) -> anyhow::Result<WindowSurface> {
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
        self.ensure_pipelines(format);
        WindowSurface::new(self, surface, config, frame_ready)
    }

    /// An output window's surface, showing black.
    fn output_surface(&self, window: Arc<Window>, target: WindowSurface) -> OutputSurface {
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

        OutputSurface {
            window,
            target,
            crossfade_params,
            bind_group,
            from_view: self.black_view.clone(),
            to_view: self.black_view.clone(),
            blending: false,
            style: [0.0, 0.0],
            badges,
            props: Vec::new(),
        }
    }

    /// The graphics adapter and API in use, for logging.
    pub fn adapter_summary(&self) -> &str {
        &self.adapter_summary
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
