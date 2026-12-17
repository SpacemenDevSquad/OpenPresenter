//! The small label in a corner of a display.

use crate::gpu::device::Gpu;
use crate::gpu::surface::OutputSurface;
use slide_render::RenderedSlide;

/// A corner of an output window where a small image (a "badge") can be
/// drawn over the slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// The `--debug` frame times.
    TopLeft,
    /// The ✕ that removes a display (ADR-0003).
    TopRight,
}

/// Space between a badge and the window's edges, in pixels.
const BADGE_MARGIN: f32 = 12.0;

/// A badge's uniform buffer, and its image while shown.
pub(crate) struct Badge {
    pub(crate) params: wgpu::Buffer,
    /// Bind group and pixel size of the image, if shown.
    pub(crate) shown: Option<(wgpu::BindGroup, u32, u32)>,
}

impl OutputSurface {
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

    /// Where a corner's badge is, in window pixels (left, top, right,
    /// bottom), if it's shown. Used to tell whether a click hit it.
    pub fn badge_rect(&self, corner: Corner) -> Option<[f32; 4]> {
        self.badges[corner as usize]
            .shown
            .as_ref()
            .map(|(_, width, height)| badge_pixels(corner, *width, *height, self.size()))
    }
}

/// Pixel rectangle (left, top, right, bottom) of a `width` x `height`
/// badge in `corner` of a window of size `screen`.
pub(crate) fn badge_pixels(
    corner: Corner,
    width: u32,
    height: u32,
    screen: (u32, u32),
) -> [f32; 4] {
    let (width, height) = (width as f32, height as f32);
    let left = match corner {
        Corner::TopLeft => BADGE_MARGIN,
        Corner::TopRight => screen.0 as f32 - BADGE_MARGIN - width,
    };
    [left, BADGE_MARGIN, left + width, BADGE_MARGIN + height]
}
