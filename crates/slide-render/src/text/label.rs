//! Text on its own, for labels.

use crate::fonts::DEFAULT_FAMILY;
use crate::placement::Clip;
use crate::renderer::{RenderError, RenderedSlide, SlideRenderer};
use crate::text::drawing::draw_buffer;
use crate::text::layout::{LINE_HEIGHT_SCALE, laid_out_height, max_line_width};
use cosmic_text::{Attrs, Buffer, Color, Family, Metrics, Shaping, Wrap};

impl SlideRenderer {
    /// Draws one line of white text at `font_size` pixels on a transparent
    /// background, in an image just big enough to hold it.
    ///
    /// Used for small on-screen labels such as the debug overlay. Text is not
    /// wrapped or fitted.
    pub fn render_label(
        &mut self,
        text: &str,
        font_size: f32,
    ) -> Result<RenderedSlide, RenderError> {
        let metrics = Metrics::relative(font_size, LINE_HEIGHT_SCALE);
        // Without a single font there is nothing to shape it with.
        if self.font_system.db().is_empty() {
            return Err(RenderError::InvalidSize {
                width: 0,
                height: 0,
            });
        }
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
        buffer.set_text(
            text,
            &Attrs::new().family(Family::Name(DEFAULT_FAMILY)),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);

        let width = max_line_width(&buffer).ceil() as u32;
        let height = laid_out_height(&buffer).ceil() as u32;
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or(RenderError::InvalidSize { width, height })?;
        let clip = Clip {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        draw_buffer(
            &mut self.font_system,
            &mut buffer,
            &mut pixmap,
            (0, 0),
            clip,
            Color::rgb(0xFF, 0xFF, 0xFF),
            0xFF,
            None,
        );

        Ok(RenderedSlide {
            width,
            height,
            rgba: pixmap.take(),
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text/label.rs"]
mod tests;
