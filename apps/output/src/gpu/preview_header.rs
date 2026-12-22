//! The row at the top of a pop-out preview: the display's name, and its
//! frame times at the right end. On macOS the window's buttons share it.

use crate::gpu::composer::to_clip;
use crate::gpu::device::Gpu;
use slide_render::RenderedSlide;

/// Height of the row, in points: macOS's title bar, whose buttons are in it.
pub(crate) const HEADER_HEIGHT: f32 = 28.0;
/// Where the name starts, in points: after the window's buttons on macOS.
const TEXT_LEFT: f32 = if cfg!(target_os = "macos") {
    78.0
} else {
    12.0
};
/// Room at the right end, in points.
const TEXT_RIGHT: f32 = 12.0;
/// The least room between the name and the frame times, in points.
const GAP: f32 = 16.0;
/// Bytes in a label's parameters: where it goes, and its color.
const LABEL_PARAMS_SIZE: u64 = 32;

/// One line of text in the row.
struct HeaderText {
    params: wgpu::Buffer,
    /// Bind group and pixel size of its image, once set.
    shown: Option<(wgpu::BindGroup, u32, u32)>,
    /// In sRGB.
    color: [u8; 3],
    /// Fits in the window, as of the last [`PreviewHeader::prepare`].
    fits: bool,
}

impl HeaderText {
    fn new(gpu: &Gpu) -> Self {
        Self {
            params: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("preview label"),
                size: LABEL_PARAMS_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            shown: None,
            color: [255, 255, 255],
            fits: false,
        }
    }

    fn set(&mut self, gpu: &Gpu, image: &RenderedSlide) {
        let view = gpu.upload(image);
        self.shown = Some((
            gpu.overlay_bind_group(&view, &self.params),
            image.width,
            image.height,
        ));
    }

    fn size(&self) -> Option<(u32, u32)> {
        self.shown
            .as_ref()
            .map(|(_, width, height)| (*width, *height))
    }

    fn write(&mut self, gpu: &Gpu, rect: Option<[f32; 4]>, window: (u32, u32), srgb: bool) {
        self.fits = rect.is_some();
        let Some(rect) = rect else {
            return;
        };
        let [red, green, blue] = self.color.map(|channel| {
            let value = f32::from(channel) / 255.0;
            if srgb { to_linear(value) } else { value }
        });
        let clip = to_clip(rect, window);
        gpu.queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[clip, [red, green, blue, 1.0]]),
        );
    }
}

/// The row's two lines of text, and how they are drawn.
pub(crate) struct PreviewHeader {
    pipeline: wgpu::RenderPipeline,
    title: HeaderText,
    info: HeaderText,
}

impl PreviewHeader {
    /// Ready to draw into surfaces of `format`; no text yet.
    pub(crate) fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("preview label"),
                source: wgpu::ShaderSource::Wgsl(include_str!("preview_label.wgsl").into()),
            });
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("preview label"),
                bind_group_layouts: &[Some(&gpu.overlay_layout)],
                immediate_size: 0,
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("preview label"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("label_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("label_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        Self {
            pipeline,
            title: HeaderText::new(gpu),
            info: HeaderText::new(gpu),
        }
    }

    /// The display's name, drawn white (see [`PreviewHeader::set_colors`]).
    pub(crate) fn set_title(&mut self, gpu: &Gpu, image: &RenderedSlide) {
        self.title.set(gpu, image);
    }

    /// The frame times, drawn white.
    pub(crate) fn set_info(&mut self, gpu: &Gpu, image: &RenderedSlide) {
        self.info.set(gpu, image);
    }

    /// The colors of the name and the frame times, in sRGB.
    pub(crate) fn set_colors(&mut self, title: [u8; 3], info: [u8; 3]) {
        self.title.color = title;
        self.info.color = info;
    }

    /// Places the text for a window of `window` pixels at `scale` pixels
    /// per point. Called before each frame is drawn.
    pub(crate) fn prepare(&mut self, gpu: &Gpu, window: (u32, u32), scale: f32, srgb: bool) {
        let (title, info) = header_layout(window, scale, self.title.size(), self.info.size());
        self.title.write(gpu, title, window, srgb);
        self.info.write(gpu, info, window, srgb);
    }

    /// Draws the text placed by [`PreviewHeader::prepare`].
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        for text in [&self.title, &self.info] {
            if let (true, Some((bind_group, _, _))) = (text.fits, &text.shown) {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..6, 0..1);
            }
        }
    }
}

/// Where the name and the frame times go in a window of `window` pixels
/// at `scale` pixels per point, given their images' pixel sizes: left,
/// top, right and bottom, in whole pixels so text stays sharp. Either is
/// left out when it doesn't fit; the frame times give way first.
pub(crate) fn header_layout(
    window: (u32, u32),
    scale: f32,
    title: Option<(u32, u32)>,
    info: Option<(u32, u32)>,
) -> (Option<[f32; 4]>, Option<[f32; 4]>) {
    let row = HEADER_HEIGHT * scale;
    let place = |left: f32, (width, height): (u32, u32)| {
        let left = left.round();
        let top = ((row - height as f32) / 2.0).round().max(0.0);
        [left, top, left + width as f32, top + height as f32]
    };
    let right_end = window.0 as f32 - TEXT_RIGHT * scale;
    let title = title
        .map(|size| place(TEXT_LEFT * scale, size))
        .filter(|rect| rect[2] <= right_end);
    let info = info
        .map(|size| place(right_end - size.0 as f32, size))
        .filter(|rect| {
            let after = title.map_or(TEXT_LEFT * scale, |title| title[2] + GAP * scale);
            rect[0] >= after
        });
    (title, info)
}

fn to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gpu/preview_header.rs"]
mod tests;
