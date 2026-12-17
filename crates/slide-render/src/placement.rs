//! Where the slide is in the image.

use crate::text::layout::{laid_out_height, max_line_width};
use cosmic_text::Buffer;
use model::SlideSize;

/// Where a slide lands in an image: scaled to fit, centered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Image pixels per slide pixel.
    pub scale: f32,
    /// Left edge of the slide in the image, in pixels.
    pub left: f32,
    /// Top edge of the slide in the image, in pixels.
    pub top: f32,
}

impl Placement {
    /// Fits a slide of `slide_size` into a `width` x `height` image, keeping
    /// its shape. The rest of the image is black bars.
    pub fn fit(slide_size: SlideSize, width: u32, height: u32) -> Self {
        let slide_width = slide_size.width.max(1) as f32;
        let slide_height = slide_size.height.max(1) as f32;
        let scale = (width as f32 / slide_width).min(height as f32 / slide_height);
        Self {
            scale,
            left: (width as f32 - slide_width * scale) / 2.0,
            top: (height as f32 - slide_height * scale) / 2.0,
        }
    }
}

/// A rectangle of pixels, `left..right` by `top..bottom`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clip {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

/// A mask that lets drawing through only inside `clip` (the slide).
/// `None` when the slide covers the whole image, so nothing needs clipping.
pub(crate) fn clip_mask(clip: Clip, width: u32, height: u32) -> Option<tiny_skia::Mask> {
    if clip.left <= 0 && clip.top <= 0 && clip.right >= width as i32 && clip.bottom >= height as i32
    {
        return None;
    }
    let mut mask = tiny_skia::Mask::new(width, height)?;
    let rect = tiny_skia::Rect::from_ltrb(
        clip.left as f32,
        clip.top as f32,
        clip.right as f32,
        clip.bottom as f32,
    )?;
    mask.fill_path(
        &tiny_skia::PathBuilder::from_rect(rect),
        tiny_skia::FillRule::Winding,
        false,
        tiny_skia::Transform::identity(),
    );
    Some(mask)
}

/// True if no line is wider than the box and all lines fit its height.
pub(crate) fn fits(buffer: &Buffer, box_width: f32, box_height: f32) -> bool {
    // Small tolerance for floating-point rounding in the layout.
    const EPSILON: f32 = 0.5;
    max_line_width(buffer) <= box_width + EPSILON && laid_out_height(buffer) <= box_height + EPSILON
}

#[cfg(test)]
#[path = "../tests/unit/placement.rs"]
mod tests;
