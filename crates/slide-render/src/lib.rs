//! # OpenPresenter slide renderer
//!
//! Turns a slide into an RGBA image.
//!
//! This is the heart of OpenPresenter's speed strategy: **draw once, show many
//! times.** Each slide is laid out and drawn a single time on the CPU. The
//! output engine uploads the result to the GPU and simply displays (or
//! crossfades) the cached texture after that. The operator window shows
//! scaled-down copies of the same images as previews.
//!
//! ## Boundaries
//!
//! - Input: `model` types. Output: an image buffer.
//! - No windowing, no GPU, no UI. This keeps it fast to test with snapshot
//!   tests (render to PNG, compare against a known-good copy).
//!
//! ## How it works (Phase 1)
//!
//! - Text is laid out with `cosmic-text` and drawn into a `tiny-skia` pixmap:
//!   white text, centered, on black.
//! - **Auto-fit:** the largest font size (between a minimum and maximum that
//!   scale with the image height) at which the text fits inside the margins,
//!   keeping the typed line breaks. Lines are only wrapped when that would
//!   need a size below the minimum.
//! - Fonts: a set of OFL fonts is compiled in ([`BUNDLED_FAMILIES`],
//!   ADR-0009). Nothing is loaded from the system, so creating a
//!   [`SlideRenderer`] is fast and output is identical on every machine.

use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap, fontdb,
};
use model::Slide;
use std::sync::Arc;

mod fonts;

pub use fonts::{BUNDLED_FAMILIES, DEFAULT_FAMILY, is_bundled};

/// Family name of the font slides are drawn in.
const FONT_FAMILY: &str = DEFAULT_FAMILY;

/// Empty space kept around the text, as a fraction of the image width
/// (left and right) and height (top and bottom).
const MARGIN_FRACTION: f32 = 0.05;

/// Largest font size, as a fraction of the image height. Short slides use
/// this size, so a one-word slide doesn't turn into a giant headline.
const MAX_FONT_FRACTION: f32 = 0.10;

/// Smallest font size, as a fraction of the image height. Below this, text
/// is unreadable from the back of a room, so long text overflows instead.
const MIN_FONT_FRACTION: f32 = 0.025;

/// Line height as a multiple of the font size.
const LINE_HEIGHT_SCALE: f32 = 1.2;

/// Errors from drawing a slide.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RenderError {
    /// The requested image size is zero or too large to allocate.
    #[error("cannot draw a slide of size {width}x{height}")]
    InvalidSize {
        /// Requested width in pixels.
        width: u32,
        /// Requested height in pixels.
        height: u32,
    },
}

/// A drawn slide: tightly packed RGBA pixels, 8 bits per channel.
///
/// Colors are **premultiplied** by alpha (as `tiny-skia` stores them). Slide
/// images are fully opaque, so this only matters for [labels](SlideRenderer::render_label).
#[derive(Clone, PartialEq, Eq)]
pub struct RenderedSlide {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes, row by row from the top-left corner.
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for RenderedSlide {
    // Printing megabytes of pixels helps no one.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RenderedSlide")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.rgba.len())
            .finish()
    }
}

/// Draws slides into images.
///
/// Holds the loaded font, so create one and reuse it. It is cheap to create
/// (no system font scan) but not free. Not shared between threads: give each
/// thread that draws its own renderer.
pub struct SlideRenderer {
    font_system: FontSystem,
}

impl Default for SlideRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SlideRenderer {
    /// Creates a renderer that uses only the bundled fonts.
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        for font in fonts::BUNDLED_FONTS {
            database.load_font_source(fontdb::Source::Binary(Arc::new(*font)));
        }
        database.set_sans_serif_family(FONT_FAMILY);
        // A fixed locale keeps line breaking identical on every machine.
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), database);
        Self { font_system }
    }

    /// Draws `slide` as white, centered text on black, auto-fitted to a
    /// `width` x `height` pixel image.
    ///
    /// Text is shrunk until every line fits inside the margins as typed. If
    /// that needs a size below the minimum, long lines wrap at word
    /// boundaries instead. If it still doesn't fit at the minimum size, words
    /// may break and the text overflows the top and bottom edges evenly.
    pub fn render(
        &mut self,
        slide: &Slide,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or(RenderError::InvalidSize { width, height })?;
        pixmap.fill(tiny_skia::Color::BLACK);

        let box_width = width as f32 * (1.0 - 2.0 * MARGIN_FRACTION);
        let box_height = height as f32 * (1.0 - 2.0 * MARGIN_FRACTION);
        let font_size = self.fit_font_size(&slide.text, box_width, box_height, height as f32);

        let mut buffer = self.layout(&slide.text, font_size, box_width, Wrap::Word);
        if !fits(&buffer, box_width, box_height) {
            // Even the minimum size is too big: allow breaking inside words.
            buffer = self.layout(&slide.text, font_size, box_width, Wrap::WordOrGlyph);
        }

        let text_height = laid_out_height(&buffer);
        let left = (width as f32 * MARGIN_FRACTION).round() as i32;
        let top = ((height as f32 - text_height) / 2.0).round() as i32;
        self.draw(&mut buffer, &mut pixmap, left, top);

        Ok(RenderedSlide {
            width,
            height,
            rgba: pixmap.take(),
        })
    }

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
        let mut buffer = Buffer::new(
            &mut self.font_system,
            Metrics::relative(font_size, LINE_HEIGHT_SCALE),
        );
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
        buffer.set_text(text, &text_attrs(), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);

        let width = max_line_width(&buffer).ceil() as u32;
        let height = laid_out_height(&buffer).ceil() as u32;
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or(RenderError::InvalidSize { width, height })?;
        self.draw(&mut buffer, &mut pixmap, 0, 0);

        Ok(RenderedSlide {
            width,
            height,
            rgba: pixmap.take(),
        })
    }

    /// Picks the font size for `text`, clamped to the min/max for `image_height`.
    ///
    /// Lyrics are written with deliberate line breaks, so the first choice is
    /// the largest size at which **every line fits on one line**. Only if that
    /// would go below the minimum are long lines wrapped (at word boundaries).
    /// If even that fails, the minimum is used.
    ///
    /// Whole pixels keep output stable and limit how many glyph sizes get
    /// rasterized.
    fn fit_font_size(
        &mut self,
        text: &str,
        box_width: f32,
        box_height: f32,
        image_height: f32,
    ) -> f32 {
        let min_size = (image_height * MIN_FONT_FRACTION).floor().max(1.0) as u32;
        let max_size = (image_height * MAX_FONT_FRACTION).floor().max(1.0) as u32;

        let size = self
            .largest_fitting_size(text, box_width, box_height, min_size, max_size, false)
            .or_else(|| {
                self.largest_fitting_size(text, box_width, box_height, min_size, max_size, true)
            })
            .unwrap_or(min_size);
        size as f32
    }

    /// Binary search for the largest size in `min_size..=max_size` at which
    /// `text` fits the box. `None` if it doesn't fit even at `min_size`.
    fn largest_fitting_size(
        &mut self,
        text: &str,
        box_width: f32,
        box_height: f32,
        min_size: u32,
        max_size: u32,
        allow_wrapping: bool,
    ) -> Option<u32> {
        let fits_at = |renderer: &mut Self, size: u32| {
            let buffer = renderer.layout(text, size as f32, box_width, Wrap::Word);
            fits(&buffer, box_width, box_height) && (allow_wrapping || !has_wrapped_lines(&buffer))
        };
        if !fits_at(self, min_size) {
            return None;
        }
        // Invariant: `low` fits, everything above `high` doesn't.
        let (mut low, mut high) = (min_size, max_size);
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

    /// Lays out `text` centered in lines no wider than `box_width`.
    fn layout(&mut self, text: &str, font_size: f32, box_width: f32, wrap: Wrap) -> Buffer {
        let mut buffer = Buffer::new(
            &mut self.font_system,
            Metrics::relative(font_size, LINE_HEIGHT_SCALE),
        );
        buffer.set_wrap(wrap);
        buffer.set_size(Some(box_width), None);
        buffer.set_text(text, &text_attrs(), Shaping::Advanced, Some(Align::Center));
        buffer.shape_until_scroll(&mut self.font_system, false);
        buffer
    }

    /// Blends the laid-out text into `pixmap` with its top-left corner at
    /// (`left`, `top`). Pixels outside the pixmap are skipped.
    fn draw(&mut self, buffer: &mut Buffer, pixmap: &mut tiny_skia::Pixmap, left: i32, top: i32) {
        let width = pixmap.width() as i32;
        let height = pixmap.height() as i32;
        let data = pixmap.data_mut();
        // A fresh glyph cache per drawing: glyphs repeat within a slide, but
        // font sizes differ between slides, so a long-lived cache would only
        // grow.
        let mut glyph_cache = SwashCache::new();
        let white = Color::rgb(0xFF, 0xFF, 0xFF);

        buffer.draw(
            &mut self.font_system,
            &mut glyph_cache,
            white,
            |x, y, rect_width, rect_height, color| {
                let alpha = u32::from(color.a());
                if alpha == 0 {
                    return;
                }
                let source = [color.r(), color.g(), color.b()].map(|channel| {
                    // Premultiply.
                    (u32::from(channel) * alpha + 127) / 255
                });
                for pixel_y in (top + y).max(0)..(top + y + rect_height as i32).min(height) {
                    for pixel_x in (left + x).max(0)..(left + x + rect_width as i32).min(width) {
                        let index = ((pixel_y * width + pixel_x) * 4) as usize;
                        let pixel = &mut data[index..index + 4];
                        // Source-over blending, premultiplied.
                        for (channel, source_channel) in pixel.iter_mut().zip(source) {
                            *channel = (source_channel
                                + (u32::from(*channel) * (255 - alpha) + 127) / 255)
                                as u8;
                        }
                        pixel[3] =
                            (alpha + (u32::from(pixel[3]) * (255 - alpha) + 127) / 255) as u8;
                    }
                }
            },
        );
    }
}

/// Text attributes for all slide text: the bundled font, default weight.
fn text_attrs() -> Attrs<'static> {
    Attrs::new().family(Family::Name(FONT_FAMILY))
}

/// True if no line is wider than the box and all lines fit its height.
fn fits(buffer: &Buffer, box_width: f32, box_height: f32) -> bool {
    // Small tolerance for floating-point rounding in the layout.
    const EPSILON: f32 = 0.5;
    max_line_width(buffer) <= box_width + EPSILON && laid_out_height(buffer) <= box_height + EPSILON
}

/// True if any line of the text was wrapped onto more than one visual line.
fn has_wrapped_lines(buffer: &Buffer) -> bool {
    buffer.layout_runs().count() > buffer.lines.len()
}

/// Width of the widest laid-out line.
fn max_line_width(buffer: &Buffer) -> f32 {
    buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0, f32::max)
}

/// Total height of all laid-out lines.
fn laid_out_height(buffer: &Buffer) -> f32 {
    buffer
        .layout_runs()
        .map(|run| run.line_top + run.line_height)
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small size keeps snapshot files tiny while still exercising layout.
    const WIDTH: u32 = 480;
    const HEIGHT: u32 = 270;

    fn render(text: &str) -> RenderedSlide {
        SlideRenderer::new()
            .render(&Slide::new(text), WIDTH, HEIGHT)
            .expect("valid size")
    }

    fn encode_png(image: &RenderedSlide) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(&image.rgba).expect("png data");
        writer.finish().expect("png finish");
        bytes
    }

    fn fitted_size(text: &str) -> f32 {
        let box_width = WIDTH as f32 * (1.0 - 2.0 * MARGIN_FRACTION);
        let box_height = HEIGHT as f32 * (1.0 - 2.0 * MARGIN_FRACTION);
        SlideRenderer::new().fit_font_size(text, box_width, box_height, HEIGHT as f32)
    }

    /// True if any pixel outside the margin box is not pure black.
    fn draws_outside_margins(image: &RenderedSlide) -> bool {
        let margin_x = (image.width as f32 * MARGIN_FRACTION) as u32;
        let margin_y = (image.height as f32 * MARGIN_FRACTION) as u32;
        (0..image.height).any(|y| {
            (0..image.width).any(|x| {
                let inside = x >= margin_x
                    && x < image.width - margin_x
                    && y >= margin_y
                    && y < image.height - margin_y;
                let index = ((y * image.width + x) * 4) as usize;
                !inside && image.rgba[index..index + 3] != [0, 0, 0]
            })
        })
    }

    #[test]
    fn every_bundled_family_is_loaded() {
        let renderer = SlideRenderer::new();
        let database = renderer.font_system.db();
        for family in BUNDLED_FAMILIES {
            let query = fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                ..fontdb::Query::default()
            };
            let id = database.query(&query).expect(family);
            let face = database.face(id).expect("face exists");
            assert!(
                face.families.iter().any(|(name, _)| name == family),
                "{family} matched {:?}",
                face.families
            );
        }
        assert!(is_bundled("noto sans"));
        assert!(!is_bundled("Comic Sans MS"));
    }

    #[test]
    fn output_has_requested_size_and_is_opaque() {
        let image = render("Hello");
        assert_eq!((image.width, image.height), (WIDTH, HEIGHT));
        assert_eq!(image.rgba.len(), (WIDTH * HEIGHT * 4) as usize);
        assert!(
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
    }

    #[test]
    fn zero_size_is_an_error() {
        let result = SlideRenderer::new().render(&Slide::new("Hi"), 0, 100);
        assert_eq!(
            result,
            Err(RenderError::InvalidSize {
                width: 0,
                height: 100
            })
        );
    }

    #[test]
    fn empty_slide_is_all_black() {
        let image = render("");
        assert!(
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [0, 0, 0, 255])
        );
    }

    #[test]
    fn short_text_uses_the_maximum_size() {
        assert_eq!(
            fitted_size("Hi"),
            (HEIGHT as f32 * MAX_FONT_FRACTION).floor()
        );
    }

    #[test]
    fn longer_text_gets_a_smaller_size() {
        let short = fitted_size("Amazing grace");
        let verse = "Amazing grace how sweet the sound\nThat saved a wretch like me\n\
                     I once was lost but now am found\nWas blind but now I see\n";
        let long = fitted_size(&verse.repeat(2));
        assert!(
            long < short,
            "long {long} should be smaller than short {short}"
        );
    }

    #[test]
    fn typed_lines_are_not_wrapped_when_shrinking_avoids_it() {
        let text = "Amazing grace, how sweet the sound\nThat saved a wretch like me";
        let box_width = WIDTH as f32 * (1.0 - 2.0 * MARGIN_FRACTION);
        let mut renderer = SlideRenderer::new();
        let size = fitted_size(text);
        let buffer = renderer.layout(text, size, box_width, Wrap::Word);
        assert!(!has_wrapped_lines(&buffer), "wrapped at {size}px");
    }

    #[test]
    fn huge_text_stops_at_the_minimum_size() {
        let text = "word ".repeat(2_000);
        assert_eq!(
            fitted_size(&text),
            (HEIGHT as f32 * MIN_FONT_FRACTION).floor()
        );
    }

    #[test]
    fn fitted_text_stays_inside_the_margins() {
        for text in [
            "Hi",
            "Amazing grace how sweet the sound\nThat saved a wretch like me",
            "One\nTwo\nThree\nFour\nFive\nSix\nSeven",
        ] {
            assert!(!draws_outside_margins(&render(text)), "{text:?}");
        }
    }

    #[test]
    fn label_is_tight_and_transparent_around_text() {
        let label = SlideRenderer::new()
            .render_label("16.7 ms", 20.0)
            .expect("label");
        assert!(label.width > 0 && label.height > 0);
        assert!(label.height < 40, "height {}", label.height);
        assert!(
            label
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] == 0)
        );
        assert!(
            label
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] == 255)
        );
    }

    #[test]
    fn snapshot_single_line() {
        insta::assert_binary_snapshot!(".png", encode_png(&render("Amazing Grace")));
    }

    #[test]
    fn snapshot_verse() {
        insta::assert_binary_snapshot!(
            ".png",
            encode_png(&render(
                "Amazing grace, how sweet the sound\nThat saved a wretch like me\n\
                 I once was lost, but now am found\nWas blind, but now I see"
            ))
        );
    }

    #[test]
    fn snapshot_long_line_wraps() {
        insta::assert_binary_snapshot!(
            ".png",
            encode_png(&render(
                "This single line is far too long to fit across the slide at the \
                 largest size, so it has to wrap onto several lines and shrink"
            ))
        );
    }

    #[test]
    fn snapshot_overflow_at_minimum_size() {
        insta::assert_binary_snapshot!(".png", encode_png(&render(&"overflow ".repeat(300))));
    }
}
