//! Drawing one element on its own: for the editor to move, and to turn it.

use crate::placement::Placement;
use crate::renderer::{RenderError, RenderedSlide, SlideRenderer};
use model::{Element, Slide, SlideSize};

impl SlideRenderer {
    /// Draws one element alone, filling a `width` x `height` image, on a
    /// transparent background, upright (a turned element's turn is left
    /// out). What reaches past its frame is cut off: see
    /// [`Self::render_whole_element`].
    pub fn render_element(
        &mut self,
        element: &Element,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        self.render_with_margin(element, 0, width, height)
    }

    /// Like [`Self::render_element`], but the image has the element's frame
    /// with its [overhang](Element::overhang) on every side, so a shadow
    /// isn't cut off. The slide editor moves this image while an element is
    /// dragged, so it follows the mouse without redrawing the slide.
    pub fn render_whole_element(
        &mut self,
        element: &Element,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        self.render_with_margin(element, element.overhang(), width, height)
    }

    fn render_with_margin(
        &mut self,
        element: &Element,
        margin: u32,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        let mut alone = element.clone();
        // A sound's icon is always the same size (ADR-0012).
        if alone.is_icon() {
            let icon = alone.shown_frame();
            *alone.frame_mut() = icon;
        }
        let frame = alone.frame_mut();
        frame.x = margin as i32;
        frame.y = margin as i32;
        frame.rotation = 0;
        let size = SlideSize {
            width: frame.width.max(1) + 2 * margin,
            height: frame.height.max(1) + 2 * margin,
        };
        let slide = Slide {
            elements: vec![alone],
            ..Slide::default()
        };
        self.render_on(&slide, size, width, height, false)
    }

    /// Draws a turned `element`: upright into an image of its own, which is
    /// then turned about the element's center onto `pixmap`. Its text is
    /// kept inside its box.
    pub(crate) fn draw_rotated(
        &mut self,
        element: &Element,
        placement: Placement,
        mask: Option<&tiny_skia::Mask>,
        pixmap: &mut tiny_skia::Pixmap,
    ) -> Result<(), RenderError> {
        let frame = *element.frame();
        let scale = placement.scale;
        let around = 2 * element.overhang();
        let width = (((frame.width + around) as f32 * scale).round() as u32).max(1);
        let height = (((frame.height + around) as f32 * scale).round() as u32).max(1);
        let upright = self.render_whole_element(element, width, height)?;
        let Some(size) = tiny_skia::IntSize::from_wh(width, height) else {
            return Ok(());
        };
        let Some(image) = tiny_skia::Pixmap::from_vec(upright.rgba, size) else {
            return Ok(());
        };
        let center_x = placement.left + (frame.x as f32 + frame.width as f32 / 2.0) * scale;
        let center_y = placement.top + (frame.y as f32 + frame.height as f32 / 2.0) * scale;
        let transform = tiny_skia::Transform::from_translate(center_x, center_y)
            .pre_rotate(frame.rotation as f32)
            .pre_translate(-(width as f32) / 2.0, -(height as f32) / 2.0);
        let paint = tiny_skia::PixmapPaint {
            quality: tiny_skia::FilterQuality::Bilinear,
            ..tiny_skia::PixmapPaint::default()
        };
        pixmap.draw_pixmap(0, 0, image.as_ref(), &paint, transform, mask);
        Ok(())
    }
}
