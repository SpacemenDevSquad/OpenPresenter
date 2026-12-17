//! The largest text that fits its box.

use crate::renderer::SlideRenderer;
use crate::text::layout::{LINE_HEIGHT_SCALE, line_height};
use crate::text::layout::{laid_out_height, max_line_width};
use cosmic_text::{Buffer, Wrap};
use model::{Element, Slide, TextBox};

/// Autosize keeps typed lines unwrapped unless wrapping allows text more
/// than twice as large.
const PREFER_TYPED_LINES: f32 = 0.5;

impl SlideRenderer {
    /// The font size each element of `slide` is drawn at, in slide pixels:
    /// a text box's own size, or with Autosize the size that fills its box.
    /// 0 for elements that aren't text. The slide editor types at this size.
    pub fn fitted_font_sizes(&mut self, slide: &Slide) -> Vec<u32> {
        slide
            .elements
            .iter()
            .map(|element| match element {
                Element::Text(text_box) if text_box.style.autosize => {
                    let family = self.resolve_family(&text_box.style.font_family);
                    let (size, _) = self.autosize(
                        text_box,
                        &family,
                        text_box.frame.width as f32,
                        text_box.frame.height as f32,
                    );
                    size as u32
                }
                Element::Text(text_box) => text_box.style.font_size,
                Element::Rectangle(_)
                | Element::Image(_)
                | Element::Ellipse(_)
                | Element::Shape(_)
                | Element::Line(_)
                | Element::Video(_)
                | Element::Audio(_)
                | Element::LiveInput(_) => 0,
            })
            .collect()
    }

    /// Autosize: the size that makes `text_box`'s text fill a box of
    /// `box_width` x `box_height` pixels, and the text laid out at it.
    ///
    /// Lyrics are written with deliberate line breaks, so keeping every typed
    /// line on one line is preferred: that size is used unless wrapping
    /// would allow text more than twice as large. If nothing fits even at
    /// 1 pixel, the text is laid out at 1 pixel and may break inside words.
    /// Whole pixels keep output stable and limit how many glyph sizes get
    /// rasterized.
    pub(crate) fn autosize(
        &mut self,
        text_box: &TextBox,
        family: &str,
        box_width: f32,
        box_height: f32,
    ) -> (f32, Buffer) {
        // A line can't be taller than the box, nor larger than the box's
        // largest size; nor smaller than its smallest (ADR-0005), even if
        // the text then doesn't fit.
        let style = &text_box.style;
        // Lines closer together than usual don't make one line lower.
        let tallest = line_height(style).max(LINE_HEIGHT_SCALE);
        let mut max_size = ((box_height / tallest).floor() as u32).max(1);
        if let Some(largest) = style.autosize_max {
            max_size = max_size.min(largest.max(1));
        }
        let min_size = style.autosize_min.unwrap_or(1).max(1);
        if min_size >= max_size {
            let size = min_size as f32;
            return (
                size,
                self.layout(text_box, family, size, box_width, Wrap::Word),
            );
        }
        let (size, buffer) =
            self.autosize_within(text_box, family, box_width, box_height, max_size);
        if size < min_size as f32 {
            let size = min_size as f32;
            return (
                size,
                self.layout(text_box, family, size, box_width, Wrap::Word),
            );
        }
        (size, buffer)
    }

    /// The largest size in `1..=max_size` at which the text fits the box
    /// (see [`Self::autosize`]).
    fn autosize_within(
        &mut self,
        text_box: &TextBox,
        family: &str,
        box_width: f32,
        box_height: f32,
        max_size: u32,
    ) -> (f32, Buffer) {
        let unwrapped =
            self.largest_fitting_size(text_box, family, box_width, box_height, max_size, false);
        let wrapped =
            self.largest_fitting_size(text_box, family, box_width, box_height, max_size, true);
        let size = match (unwrapped, wrapped) {
            (Some(unwrapped), Some(wrapped))
                if unwrapped as f32 >= wrapped as f32 * PREFER_TYPED_LINES =>
            {
                unwrapped
            }
            (_, Some(wrapped)) => wrapped,
            (Some(unwrapped), None) => unwrapped,
            (None, None) => {
                let buffer = self.layout(text_box, family, 1.0, box_width, Wrap::WordOrGlyph);
                return (1.0, buffer);
            }
        } as f32;
        let buffer = self.layout(text_box, family, size, box_width, Wrap::Word);
        (size, buffer)
    }

    /// Binary search for the largest size in `1..=max_size` at which the
    /// text fits the box. `None` if it doesn't fit even at 1 pixel.
    fn largest_fitting_size(
        &mut self,
        text_box: &TextBox,
        family: &str,
        box_width: f32,
        box_height: f32,
        max_size: u32,
        allow_wrapping: bool,
    ) -> Option<u32> {
        let fits_at = |renderer: &mut Self, size: u32| {
            let buffer = renderer.layout(text_box, family, size as f32, box_width, Wrap::Word);
            fits(&buffer, box_width, box_height) && (allow_wrapping || !has_wrapped_lines(&buffer))
        };
        if !fits_at(self, 1) {
            return None;
        }
        // Invariant: `low` fits, everything above `high` doesn't.
        let (mut low, mut high) = (1, max_size);
        while low < high {
            let middle = (low + high).div_ceil(2);
            if fits_at(self, middle) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        Some(low)
    }
}

/// True if any line of the text was wrapped onto more than one visual line.
fn has_wrapped_lines(buffer: &Buffer) -> bool {
    buffer.layout_runs().count() > buffer.lines.len()
}

/// True if no line is wider than the box and all lines fit its height.
fn fits(buffer: &Buffer, box_width: f32, box_height: f32) -> bool {
    // Small tolerance for floating-point rounding in the layout.
    const EPSILON: f32 = 0.5;
    max_line_width(buffer) <= box_width + EPSILON && laid_out_height(buffer) <= box_height + EPSILON
}

#[cfg(test)]
#[path = "../../tests/unit/text/autosize.rs"]
mod tests;
