//! # OpenPresenter slide renderer
//!
//! Turns a slide into an RGBA image.
//!
//! This is the heart of OpenPresenter's speed strategy: **draw once, show many
//! times.** Each slide is laid out and drawn a single time on the CPU. The
//! output engine uploads the result to the GPU and simply displays (or
//! crossfades) the cached texture after that. The operator window shows
//! scaled-down copies of the same images as previews, and the slide editor
//! shows a larger one.
//!
//! ## Boundaries
//!
//! - Input: `model` types. Output: an image buffer.
//! - No windowing, no GPU, no UI. This keeps it fast to test with snapshot
//!   tests (render to PNG, compare against a known-good copy).
//!
//! ## How it works
//!
//! - A slide is designed at its [`SlideSize`]. It is scaled to fit the
//!   image, and if the shapes differ, the rest is black bars (ADR-0009).
//! - Each [`TextBox`] is laid out with `cosmic-text` in its own style and
//!   drawn into a `tiny-skia` pixmap, centred top to bottom in its box, and
//!   clipped to the slide.
//! - **Shrink to fit:** the largest whole size, up to the box's font size,
//!   at which the typed lines fit the box without wrapping. If that would go
//!   below a quarter of the font size, lines wrap at word boundaries; if even
//!   that doesn't fit, the text overflows evenly above and below.
//! - **Fonts:** a set of OFL fonts is compiled in ([`BUNDLED_FAMILIES`]).
//!   System fonts are loaded only when a slide asks for a family that isn't
//!   bundled, once per renderer. A family that can't be found is drawn in
//!   [`DEFAULT_FAMILY`]. Slides that only use bundled fonts look identical
//!   on every machine.

use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache,
    UnderlineStyle, Weight, Wrap, fontdb,
};
use model::{Slide, SlideSize, TextAlignment, TextBox, TextStyle};
use std::sync::Arc;

mod fonts;

pub use fonts::{BUNDLED_FAMILIES, DEFAULT_FAMILY, is_bundled};

/// With shrink to fit, text is never drawn smaller than this fraction of
/// the box's font size. Smaller is unreadable from the back of a room, so
/// longer text overflows instead.
const MIN_SHRINK_FRACTION: f32 = 0.25;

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

/// Where a slide lands in an image: scaled to fit, centred.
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
struct Clip {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Draws slides into images.
///
/// Holds the loaded fonts, so create one and reuse it. Creating one is cheap
/// (no system font scan) but not free. Not shared between threads: give each
/// thread that draws its own renderer.
pub struct SlideRenderer {
    font_system: FontSystem,
    /// True once system fonts have been loaded (they are loaded at most
    /// once, the first time a slide needs one).
    system_fonts_loaded: bool,
}

impl Default for SlideRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SlideRenderer {
    /// Creates a renderer with the bundled fonts. System fonts are loaded
    /// later, only if a slide needs one.
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        for font in fonts::BUNDLED_FONTS {
            database.load_font_source(fontdb::Source::Binary(Arc::new(*font)));
        }
        database.set_sans_serif_family(DEFAULT_FAMILY);
        // A fixed locale keeps line breaking identical on every machine.
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), database);
        Self {
            font_system,
            system_fonts_loaded: false,
        }
    }

    /// Draws `slide`, designed at `slide_size`, into a `width` x `height`
    /// image: scaled to fit, with black bars if the shapes differ.
    pub fn render(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        self.render_except(slide, slide_size, width, height, None)
    }

    /// Like [`render`](Self::render), but leaves out the text box at index
    /// `hidden` (the slide editor draws that one itself while it is being
    /// typed into).
    pub fn render_except(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
        hidden: Option<usize>,
    ) -> Result<RenderedSlide, RenderError> {
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or(RenderError::InvalidSize { width, height })?;
        pixmap.fill(tiny_skia::Color::BLACK);

        let placement = Placement::fit(slide_size, width, height);
        let slide_clip = Clip {
            left: placement.left.round() as i32,
            top: placement.top.round() as i32,
            right: (placement.left + slide_size.width as f32 * placement.scale).round() as i32,
            bottom: (placement.top + slide_size.height as f32 * placement.scale).round() as i32,
        };
        for (index, text_box) in slide.text_boxes.iter().enumerate() {
            if Some(index) == hidden || text_box.text.is_empty() {
                continue;
            }
            self.draw_text_box(text_box, placement, slide_clip, &mut pixmap);
        }

        Ok(RenderedSlide {
            width,
            height,
            rgba: pixmap.take(),
        })
    }

    /// The font size each text box of `slide` is drawn at, in slide pixels.
    /// It differs from the box's own size only when shrink to fit made the
    /// text smaller. The slide editor types at this size.
    pub fn fitted_font_sizes(&mut self, slide: &Slide) -> Vec<u32> {
        slide
            .text_boxes
            .iter()
            .map(|text_box| {
                if !text_box.style.shrink_to_fit {
                    return text_box.style.font_size;
                }
                let family = self.resolve_family(&text_box.style.font_family);
                let (size, _) = self.fit(
                    text_box,
                    &family,
                    text_box.width as f32,
                    text_box.height as f32,
                    text_box.style.font_size as f32,
                );
                size as u32
            })
            .collect()
    }

    /// True if `family` is bundled or installed on this computer. May load
    /// the system fonts (once), which can take a moment.
    pub fn has_family(&mut self, family: &str) -> bool {
        self.resolve_family(family) == family || family.eq_ignore_ascii_case(DEFAULT_FAMILY)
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
        );

        Ok(RenderedSlide {
            width,
            height,
            rgba: pixmap.take(),
        })
    }

    /// Lays out and draws one text box.
    fn draw_text_box(
        &mut self,
        text_box: &TextBox,
        placement: Placement,
        slide_clip: Clip,
        pixmap: &mut tiny_skia::Pixmap,
    ) {
        let scale = placement.scale;
        let box_width = text_box.width as f32 * scale;
        let box_height = text_box.height as f32 * scale;
        let family = self.resolve_family(&text_box.style.font_family);
        let font_size = text_box.style.font_size as f32 * scale;

        let mut buffer = if text_box.style.shrink_to_fit {
            self.fit(text_box, &family, box_width, box_height, font_size)
                .1
        } else {
            self.layout(text_box, &family, font_size, box_width, Wrap::Word)
        };
        if text_box.style.shrink_to_fit && !fits(&buffer, box_width, box_height) {
            // Even the smallest size is too big: allow breaking inside words.
            let size = buffer.metrics().font_size;
            buffer = self.layout(text_box, &family, size, box_width, Wrap::WordOrGlyph);
        }

        let left = placement.left + text_box.x as f32 * scale;
        let top = placement.top
            + text_box.y as f32 * scale
            + (box_height - laid_out_height(&buffer)) / 2.0;
        let color = text_box.style.color;
        draw_buffer(
            &mut self.font_system,
            &mut buffer,
            pixmap,
            (left.round() as i32, top.round() as i32),
            slide_clip,
            Color::rgb(color.red, color.green, color.blue),
        );
    }

    /// Shrink to fit: the size to draw `text_box` at in a box of
    /// `box_width` x `box_height` pixels, at most `max_size`, and the text
    /// laid out at that size.
    ///
    /// Lyrics are written with deliberate line breaks, so the first choice is
    /// the largest size at which **every line fits on one line**. Only if that
    /// would go below the minimum are long lines wrapped (at word boundaries).
    /// If even that fails, the minimum is used. Whole pixels keep output
    /// stable and limit how many glyph sizes get rasterized.
    fn fit(
        &mut self,
        text_box: &TextBox,
        family: &str,
        box_width: f32,
        box_height: f32,
        max_size: f32,
    ) -> (f32, Buffer) {
        let max_size = max_size.floor().max(1.0) as u32;
        let min_size = ((max_size as f32 * MIN_SHRINK_FRACTION).floor() as u32).max(1);
        let size = self
            .largest_fitting_size(
                text_box, family, box_width, box_height, min_size, max_size, false,
            )
            .or_else(|| {
                self.largest_fitting_size(
                    text_box, family, box_width, box_height, min_size, max_size, true,
                )
            })
            .unwrap_or(min_size) as f32;
        let buffer = self.layout(text_box, family, size, box_width, Wrap::Word);
        (size, buffer)
    }

    /// Binary search for the largest size in `min_size..=max_size` at which
    /// the text fits the box. `None` if it doesn't fit even at `min_size`.
    #[allow(clippy::too_many_arguments)] // All are needed; a struct would only rename them.
    fn largest_fitting_size(
        &mut self,
        text_box: &TextBox,
        family: &str,
        box_width: f32,
        box_height: f32,
        min_size: u32,
        max_size: u32,
        allow_wrapping: bool,
    ) -> Option<u32> {
        let fits_at = |renderer: &mut Self, size: u32| {
            let buffer = renderer.layout(text_box, family, size as f32, box_width, Wrap::Word);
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

    /// Lays out a text box's text in its style, in lines no wider than
    /// `box_width`.
    fn layout(
        &mut self,
        text_box: &TextBox,
        family: &str,
        font_size: f32,
        box_width: f32,
        wrap: Wrap,
    ) -> Buffer {
        let mut buffer = Buffer::new(
            &mut self.font_system,
            Metrics::relative(font_size, LINE_HEIGHT_SCALE),
        );
        buffer.set_wrap(wrap);
        buffer.set_size(Some(box_width), None);
        let align = match text_box.style.alignment {
            TextAlignment::Left => Align::Left,
            TextAlignment::Center => Align::Center,
            TextAlignment::Right => Align::Right,
        };
        buffer.set_text(
            &text_box.text,
            &text_attrs(&text_box.style, family),
            Shaping::Advanced,
            Some(align),
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        buffer
    }

    /// The family name to draw `family` with: itself if it's bundled or
    /// installed, otherwise [`DEFAULT_FAMILY`]. Loads the system fonts the
    /// first time a family isn't bundled.
    fn resolve_family(&mut self, family: &str) -> String {
        if let Some(found) = find_family(self.font_system.db(), family) {
            return found;
        }
        if !self.system_fonts_loaded {
            self.system_fonts_loaded = true;
            let started = std::time::Instant::now();
            // `db_mut` also forgets cosmic-text's cached font matches.
            self.font_system.db_mut().load_system_fonts();
            tracing::debug!(
                elapsed_ms = started.elapsed().as_millis() as u64,
                faces = self.font_system.db().len(),
                "loaded system fonts"
            );
            if let Some(found) = find_family(self.font_system.db(), family) {
                return found;
            }
        }
        DEFAULT_FAMILY.to_string()
    }
}

/// Every font family installed on this computer, sorted, without the
/// bundled ones. Scans the system fonts, which can take a moment: call it
/// off the UI thread.
pub fn system_font_families() -> Vec<String> {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let mut families: Vec<String> = database
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        // Names starting with "." are hidden system fonts on macOS.
        .filter(|name| !name.starts_with('.') && !is_bundled(name))
        .collect();
    families.sort_by_key(|name| name.to_lowercase());
    families.dedup();
    families
}

/// The exact family name in `database` that matches `family`, ignoring
/// capitals.
fn find_family(database: &fontdb::Database, family: &str) -> Option<String> {
    database.faces().find_map(|face| {
        face.families
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(family))
            .map(|(name, _)| name.clone())
    })
}

/// Text attributes for a style, using `family` (already resolved).
fn text_attrs<'a>(style: &TextStyle, family: &'a str) -> Attrs<'a> {
    let color = style.color;
    let mut attrs = Attrs::new()
        .family(Family::Name(family))
        .weight(Weight(style.weight.clamp(1, 1000)))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        })
        .color(Color::rgb(color.red, color.green, color.blue));
    if style.underline {
        attrs = attrs.underline(UnderlineStyle::Single);
    }
    if style.strikethrough {
        attrs = attrs.strikethrough();
    }
    attrs
}

/// Blends the laid-out text into `pixmap` with its top-left corner at
/// `origin`. Only pixels inside `clip` (and the pixmap) are drawn.
fn draw_buffer(
    font_system: &mut FontSystem,
    buffer: &mut Buffer,
    pixmap: &mut tiny_skia::Pixmap,
    origin: (i32, i32),
    clip: Clip,
    color: Color,
) {
    let (left, top) = origin;
    let width = pixmap.width() as i32;
    let clip = Clip {
        left: clip.left.max(0),
        top: clip.top.max(0),
        right: clip.right.min(width),
        bottom: clip.bottom.min(pixmap.height() as i32),
    };
    let data = pixmap.data_mut();
    // A fresh glyph cache per drawing: glyphs repeat within a slide, but
    // font sizes differ between slides, so a long-lived cache would only
    // grow.
    let mut glyph_cache = SwashCache::new();

    buffer.draw(
        font_system,
        &mut glyph_cache,
        color,
        |x, y, rect_width, rect_height, color| {
            let alpha = u32::from(color.a());
            if alpha == 0 {
                return;
            }
            let source = [color.r(), color.g(), color.b()].map(|channel| {
                // Premultiply.
                (u32::from(channel) * alpha + 127) / 255
            });
            for pixel_y in (top + y).max(clip.top)..(top + y + rect_height as i32).min(clip.bottom)
            {
                for pixel_x in
                    (left + x).max(clip.left)..(left + x + rect_width as i32).min(clip.right)
                {
                    let index = ((pixel_y * width + pixel_x) * 4) as usize;
                    let pixel = &mut data[index..index + 4];
                    // Source-over blending, premultiplied.
                    for (channel, source_channel) in pixel.iter_mut().zip(source) {
                        *channel = (source_channel
                            + (u32::from(*channel) * (255 - alpha) + 127) / 255)
                            as u8;
                    }
                    pixel[3] = (alpha + (u32::from(pixel[3]) * (255 - alpha) + 127) / 255) as u8;
                }
            }
        },
    );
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
    use model::Rgb;

    /// Small size keeps snapshot files tiny while still exercising layout.
    const WIDTH: u32 = 480;
    const HEIGHT: u32 = 270;
    const SIZE: SlideSize = SlideSize::WIDESCREEN;

    fn render(text: &str) -> RenderedSlide {
        render_slide(&Slide::from_text(text, SIZE))
    }

    fn render_slide(slide: &Slide) -> RenderedSlide {
        SlideRenderer::new()
            .render(slide, SIZE, WIDTH, HEIGHT)
            .expect("valid size")
    }

    /// A slide with one text box in `style`, filling the slide.
    fn styled(text: &str, change: impl FnOnce(&mut TextStyle)) -> Slide {
        let mut slide = Slide::from_text(text, SIZE);
        change(&mut slide.text_boxes[0].style);
        slide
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

    fn pixel(image: &RenderedSlide, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * image.width + x) * 4) as usize;
        image.rgba[index..index + 4].try_into().expect("four bytes")
    }

    /// Pixels that aren't black.
    fn lit(image: &RenderedSlide) -> impl Iterator<Item = (u32, u32)> + '_ {
        (0..image.height).flat_map(move |y| {
            (0..image.width)
                .filter(move |&x| pixel(image, x, y)[..3] != [0, 0, 0])
                .map(move |x| (x, y))
        })
    }

    /// Sum of brightness over the image: more ink, bigger number.
    fn ink(image: &RenderedSlide) -> u64 {
        image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| u64::from(pixel[0]) + u64::from(pixel[1]) + u64::from(pixel[2]))
            .sum()
    }

    fn fitted_size(text: &str) -> u32 {
        SlideRenderer::new().fitted_font_sizes(&Slide::from_text(text, SIZE))[0]
    }

    /// True if any pixel outside the 5% margin is not pure black.
    fn draws_outside_margins(image: &RenderedSlide) -> bool {
        let margin_x = (image.width as f32 * 0.05) as u32;
        let margin_y = (image.height as f32 * 0.05) as u32;
        lit(image).any(|(x, y)| {
            x < margin_x
                || x >= image.width - margin_x
                || y < margin_y
                || y >= image.height - margin_y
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
        assert_eq!(DEFAULT_FAMILY, model::DEFAULT_FONT_FAMILY);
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
        let result = SlideRenderer::new().render(&Slide::from_text("Hi", SIZE), SIZE, 0, 100);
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
        for image in [render(""), render_slide(&Slide::default())] {
            assert_eq!(lit(&image).count(), 0);
        }
    }

    #[test]
    fn short_text_uses_the_box_font_size() {
        assert_eq!(fitted_size("Hi"), 108);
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
    fn without_shrink_to_fit_the_size_stays() {
        let slide = styled(&"word ".repeat(200), |style| style.shrink_to_fit = false);
        assert_eq!(SlideRenderer::new().fitted_font_sizes(&slide), [108]);
    }

    #[test]
    fn huge_text_stops_at_a_quarter_of_the_size() {
        assert_eq!(fitted_size(&"word ".repeat(2_000)), 27);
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
    fn a_narrower_slide_gets_black_bars() {
        let slide = Slide::from_text("Wide words across", SlideSize::STANDARD);
        let image = SlideRenderer::new()
            .render(&slide, SlideSize::STANDARD, WIDTH, HEIGHT)
            .expect("valid size");
        // A 4:3 slide 270 high is 360 wide: 60-pixel bars on each side.
        assert!(lit(&image).all(|(x, _)| (60..420).contains(&x)));
        assert!(lit(&image).count() > 0);
    }

    #[test]
    fn text_is_clipped_to_the_slide() {
        let mut slide = styled("Overflowing", |style| style.shrink_to_fit = false);
        slide.text_boxes[0].x = -2000;
        slide.text_boxes[0].width = 6000;
        let image = SlideRenderer::new()
            .render(&slide, SlideSize::STANDARD, WIDTH, HEIGHT)
            .expect("valid size");
        assert!(lit(&image).all(|(x, _)| (60..420).contains(&x)));
    }

    #[test]
    fn text_has_its_colour() {
        let slide = styled("Red", |style| style.color = Rgb::new(255, 0, 0));
        let image = render_slide(&slide);
        assert!(lit(&image).count() > 0);
        assert!(lit(&image).all(|(x, y)| {
            let [red, green, blue, _] = pixel(&image, x, y);
            red > 0 && green == 0 && blue == 0
        }));
    }

    #[test]
    fn bold_uses_more_ink_than_thin() {
        let thin = render_slide(&styled("Weight", |style| style.weight = 100));
        let regular = render_slide(&styled("Weight", |style| style.weight = 400));
        let bold = render_slide(&styled("Weight", |style| style.weight = 900));
        assert!(ink(&thin) < ink(&regular), "thin vs regular");
        assert!(ink(&regular) < ink(&bold), "regular vs bold");
    }

    #[test]
    fn italic_underline_and_strikethrough_change_the_drawing() {
        let plain = render_slide(&styled("Style", |_| {}));
        let italic = render_slide(&styled("Style", |style| style.italic = true));
        let underline = render_slide(&styled("Style", |style| style.underline = true));
        let strike = render_slide(&styled("Style", |style| style.strikethrough = true));
        assert_ne!(plain, italic);
        assert!(ink(&underline) > ink(&plain));
        assert!(ink(&strike) > ink(&plain));
        assert_ne!(underline, strike);
    }

    #[test]
    fn alignment_moves_the_text() {
        let leftmost = |alignment| {
            let image = render_slide(&styled("Hi", |style| style.alignment = alignment));
            lit(&image).map(|(x, _)| x).min().expect("text drawn")
        };
        let left = leftmost(TextAlignment::Left);
        let center = leftmost(TextAlignment::Center);
        let right = leftmost(TextAlignment::Right);
        assert!(left < center && center < right, "{left} {center} {right}");
        // The box starts at 5% of 480 = 24 pixels.
        assert!((24..32).contains(&left), "{left}");
    }

    #[test]
    fn every_bundled_family_draws_differently() {
        let images: Vec<RenderedSlide> = BUNDLED_FAMILIES
            .iter()
            .map(|family| {
                render_slide(&styled("Grace", |style| {
                    style.font_family = (*family).into()
                }))
            })
            .collect();
        for (index, image) in images.iter().enumerate() {
            for other in &images[index + 1..] {
                assert_ne!(image, other);
            }
        }
    }

    #[test]
    fn a_missing_family_falls_back_to_the_default() {
        let mut renderer = SlideRenderer::new();
        assert!(!renderer.has_family("No Such Font Family 123"));
        assert!(renderer.has_family("Montserrat"));
        let missing = render_slide(&styled("Grace", |style| {
            style.font_family = "No Such Font Family 123".into()
        }));
        assert_eq!(missing, render("Grace"));
    }

    #[test]
    fn a_hidden_box_is_left_out() {
        let mut slide = Slide::from_text("Shown", SIZE);
        slide.text_boxes.push(TextBox {
            y: 0,
            height: 200,
            ..TextBox::filling(SIZE, "Hidden")
        });
        let mut renderer = SlideRenderer::new();
        let all = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("drawn");
        let without = renderer
            .render_except(&slide, SIZE, WIDTH, HEIGHT, Some(1))
            .expect("drawn");
        assert_eq!(without, render("Shown"));
        assert_ne!(all, without);
    }

    #[test]
    fn placement_centres_the_slide() {
        let placement = Placement::fit(SlideSize::STANDARD, 1920, 1080);
        assert_eq!(placement.scale, 1.0);
        assert_eq!((placement.left, placement.top), (240.0, 0.0));
        let placement = Placement::fit(SlideSize::WIDESCREEN, 1440, 1080);
        assert_eq!(placement.scale, 0.75);
        assert_eq!((placement.left, placement.top), (0.0, 135.0));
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

    #[test]
    fn snapshot_styled_boxes_on_a_4_3_slide() {
        let size = SlideSize::STANDARD;
        let mut slide = Slide::default();
        let mut title = TextBox {
            x: 80,
            y: 60,
            width: 1280,
            height: 300,
            ..TextBox::filling(size, "Montserrat Black")
        };
        title.style.font_family = "Montserrat".into();
        title.style.weight = 900;
        title.style.color = Rgb::new(0x8B, 0x5C, 0xF6);
        title.style.alignment = TextAlignment::Left;
        slide.text_boxes.push(title);
        let mut body = TextBox {
            x: 80,
            y: 420,
            width: 1280,
            height: 600,
            ..TextBox::filling(size, "Lora italic, underlined\nand struck through")
        };
        body.style.font_family = "Lora".into();
        body.style.italic = true;
        body.style.underline = true;
        body.style.strikethrough = true;
        body.style.shrink_to_fit = false;
        body.style.font_size = 80;
        body.style.alignment = TextAlignment::Right;
        slide.text_boxes.push(body);
        let image = SlideRenderer::new()
            .render(&slide, size, WIDTH, HEIGHT)
            .expect("drawn");
        insta::assert_binary_snapshot!(".png", encode_png(&image));
    }
}
