//! Converting video frames from YUV to RGB on the GPU (ADR-0011).
//!
//! Decoders make frames as planes: brightness (Y) at full size, and the
//! blue and red differences (Cb, Cr) at half size. Turning them into RGBA
//! on the processor cost more than decoding them in hardware. Instead the
//! planes go to the GPU as they are (half the bytes of RGBA), and one
//! small render pass per frame writes the video's RGBA texture, which is
//! then drawn like before.

use crate::gpu::device::Gpu;
use crate::gpu::textures::VideoTexture;

/// How a frame's planes are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneLayout {
    /// Y, then Cb and Cr interleaved in one half-size plane (what hardware
    /// decoders make).
    Nv12,
    /// Y, Cb and Cr each in their own plane (what software decoders make).
    I420,
}

/// How a frame's colors are stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YuvColors {
    /// The color matrix's red and blue weights (Kr, Kb): BT.709 for HD,
    /// BT.601 for SD.
    pub red_weight: f32,
    pub blue_weight: f32,
    /// 0–255 rather than 16–235.
    pub full_range: bool,
}

impl YuvColors {
    /// BT.709, video range: HD video.
    pub const BT709: Self = Self {
        red_weight: 0.2126,
        blue_weight: 0.0722,
        full_range: false,
    };
    /// BT.601, video range: SD video.
    pub const BT601: Self = Self {
        red_weight: 0.299,
        blue_weight: 0.114,
        full_range: false,
    };
    /// BT.2020, video range: UHD and HDR video.
    pub const BT2020: Self = Self {
        red_weight: 0.2627,
        blue_weight: 0.0593,
        full_range: false,
    };
}

/// A decoded frame's planes, as GStreamer hands them over.
pub struct YuvFrame<'a> {
    pub layout: PlaneLayout,
    pub width: u32,
    pub height: u32,
    /// Y, then Cb and Cr (NV12: both in the second; the third is unused).
    pub planes: [&'a [u8]; 3],
    /// Bytes per row of each plane.
    pub strides: [u32; 3],
    pub colors: YuvColors,
}

/// The shader and pipeline that convert frames, made once.
pub(crate) struct YuvConverter {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    /// The videos' textures store sRGB.
    srgb: bool,
}

/// One video's plane textures, made when its first frame arrives.
pub(crate) struct YuvPlanes {
    layout: PlaneLayout,
    textures: [wgpu::Texture; 3],
    params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl YuvConverter {
    /// The converter for video textures of `format`.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("yuv.wgsl"));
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
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("yuv"),
            entries: &[
                texture_entry(0),
                texture_entry(1),
                texture_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("yuv"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("yuv"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("yuv_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("yuv_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("yuv planes"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            pipeline,
            sampler,
            srgb: format.is_srgb(),
        }
    }

    /// Uploads `frame`'s planes and converts them into `video`'s texture.
    pub(crate) fn convert(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        video: &VideoTexture,
        frame: &YuvFrame<'_>,
    ) {
        if (frame.width, frame.height) != video.size() {
            return;
        }
        let mut planes = video.planes.borrow_mut();
        if planes
            .as_ref()
            .is_none_or(|planes| planes.layout != frame.layout)
        {
            *planes = Some(self.planes(device, frame));
        }
        let Some(planes) = planes.as_ref() else {
            return;
        };
        let used = match frame.layout {
            PlaneLayout::Nv12 => 2,
            PlaneLayout::I420 => 3,
        };
        for (index, texture) in planes.textures.iter().enumerate().take(used) {
            let size = texture.size();
            let bytes_per_pixel = if index > 0 && frame.layout == PlaneLayout::Nv12 {
                2
            } else {
                1
            };
            let stride = frame.strides[index];
            let needed = stride as usize * (size.height as usize - 1)
                + (size.width * bytes_per_pixel) as usize;
            if stride < size.width * bytes_per_pixel || frame.planes[index].len() < needed {
                tracing::warn!(plane = index, "a video frame's plane is too small");
                return;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                frame.planes[index],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size.height),
                },
                size,
            );
        }
        let colors = frame.colors;
        let flag = |on: bool| if on { 1.0f32 } else { 0.0 };
        queue.write_buffer(
            &planes.params,
            0,
            bytemuck::bytes_of(&[
                colors.red_weight,
                colors.blue_weight,
                flag(colors.full_range),
                flag(self.srgb),
                flag(frame.layout == PlaneLayout::Nv12),
                0.0,
                0.0,
                0.0,
            ]),
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("convert video frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("convert video frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: video.view(),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &planes.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }

    /// Plane textures for frames like `frame`.
    fn planes(&self, device: &wgpu::Device, frame: &YuvFrame<'_>) -> YuvPlanes {
        let half = (
            frame.width.div_ceil(2).max(1),
            frame.height.div_ceil(2).max(1),
        );
        let plane = |label, (width, height): (u32, u32), format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let luma = plane(
            "video luma",
            (frame.width.max(1), frame.height.max(1)),
            wgpu::TextureFormat::R8Unorm,
        );
        let textures = match frame.layout {
            PlaneLayout::Nv12 => [
                luma,
                plane("video color", half, wgpu::TextureFormat::Rg8Unorm),
                // Unused, but every binding needs a texture.
                plane("unused", (1, 1), wgpu::TextureFormat::R8Unorm),
            ],
            PlaneLayout::I420 => [
                luma,
                plane("video blue", half, wgpu::TextureFormat::R8Unorm),
                plane("video red", half, wgpu::TextureFormat::R8Unorm),
            ],
        };
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuv"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let views: Vec<wgpu::TextureView> = textures
            .iter()
            .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()))
            .collect();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("yuv"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        YuvPlanes {
            layout: frame.layout,
            textures,
            params,
            bind_group,
        }
    }
}

impl Gpu {
    /// Converts a decoded YUV frame into `video`'s texture on the GPU.
    /// Frames of another size are skipped.
    pub fn write_yuv_frame(&self, video: &VideoTexture, frame: &YuvFrame<'_>) {
        self.yuv.convert(&self.device, &self.queue, video, frame);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gpu/yuv.rs"]
mod tests;
