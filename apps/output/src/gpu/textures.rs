//! Images on the graphics card.

use crate::gpu::device::Gpu;
use slide_render::RenderedSlide;

impl Gpu {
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

    /// A texture for a playing video's frames (ADR-0011), shared by every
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
            // Written by uploads (GIFs, live pictures) or by the YUV
            // conversion (videos).
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        VideoTexture {
            texture,
            view,
            planes: std::cell::RefCell::new(None),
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
}

/// A playing video's frames on the GPU ([`Gpu::video_texture`]).
pub struct VideoTexture {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// A video's plane textures, once its first YUV frame arrived.
    pub(crate) planes: std::cell::RefCell<Option<crate::gpu::yuv::YuvPlanes>>,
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

pub(crate) fn upload_texture(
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
