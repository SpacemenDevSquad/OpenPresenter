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
//! - Elements are drawn back to front into a `tiny-skia` pixmap and clipped
//!   to the slide. A [`TextBox`] is laid out with `cosmic-text` in its own
//!   style, centered top to bottom in its box; at a fixed size long lines wrap
//!   and too much text overflows evenly above and below. A
//!   [`Rectangle`](model::Rectangle) is filled, then outlined inside its
//!   frame (solid, dashed or dotted, with rounded corners); an
//!   [`Ellipse`](model::Ellipse) the same, as an oval filling its frame,
//!   and a [`Shape`](model::Shape) as a triangle, star or heart filling
//!   its frame (ADR-0061).
//! - **Autosize:** the largest whole size at which the text fits its box,
//!   preferring to keep typed lines unwrapped (ADR-0010).
//! - **Fonts:** a set of OFL fonts ([`BUNDLED_FAMILIES`]) is read from one
//!   fonts folder shared with the other program ([`bundled_fonts_dir`]).
//!   System fonts are loaded only when a slide asks for a family that isn't
//!   bundled, once per renderer. A family that can't be found is drawn in
//!   [`DEFAULT_FAMILY`]. Slides that only use bundled fonts look identical
//!   on every machine.

use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, FontSystem, LayoutRun, LegacyRenderer, Metrics, Renderer,
    Shaping, Style, SwashCache, UnderlineStyle, Weight, Wrap, fontdb, render_decoration,
};
use model::{
    Element, Outline, Slide, SlideSize, StrokeStyle, TextAlignment, TextBox, TextSpan, TextStyle,
    VerticalAlignment,
};

mod fonts;
mod images;

pub use fonts::{
    BUNDLED_FAMILIES, DEFAULT_FAMILY, bundled_font_files, bundled_fonts_dir, is_bundled,
};
pub use images::ImageSource;

/// Autosize keeps typed lines unwrapped unless wrapping allows text more
/// than twice as large.
const PREFER_TYPED_LINES: f32 = 0.5;

/// Length of one dash of a dashed outline, and the gap after it, in
/// outline widths.
const DASH: [f32; 2] = [3.0, 2.0];

/// How far apart the dots of a dotted outline are, in outline widths.
const DOT_SPACING: f32 = 2.0;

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

/// A slide with moving elements (videos, animated pictures), drawn for
/// playing them ([`SlideRenderer::render_moving`], ADR-0053): what to draw,
/// bottom to top.
#[derive(Debug, Clone)]
pub struct MovingLayers {
    /// Still images and moving elements, bottom to top. The first is always
    /// a still image (the slide's background); still images between moving
    /// elements are left out when nothing is in them.
    pub draws: Vec<LayerDraw>,
}

/// One step of drawing a slide with moving elements.
#[derive(Debug, Clone)]
pub enum LayerDraw {
    /// Still elements: the first on the slide's background, the others on
    /// transparency (premultiplied).
    Still(RenderedSlide),
    /// A moving element, drawn by the caller frame by frame: the element,
    /// and where it goes in the image, in pixels (left, top, width,
    /// height). Its background is in the still image under it and its
    /// outline in the one over it.
    Moving {
        /// The element (a video, or an animated picture).
        element: Element,
        /// Where it goes, in pixels.
        rect: [f32; 4],
    },
}

impl MovingLayers {
    /// The moving elements, bottom to top.
    pub fn moving(&self) -> impl Iterator<Item = (&Element, [f32; 4])> {
        self.draws.iter().filter_map(|draw| match draw {
            LayerDraw::Moving { element, rect } => Some((element, *rect)),
            LayerDraw::Still(_) => None,
        })
    }
}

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
    /// Pictures (ADR-0023): where they come from, and the ones already
    /// decoded.
    images: images::Images,
    /// Sounds show as an icon (the operator's editor and thumbnails); the
    /// output and the live preview leave it off (ADR-0055).
    show_audio: bool,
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
        // Without the bundled fonts, the computer's own fonts stand in, so
        // slides still show text.
        let bundled = fonts::load_bundled(&mut database);
        if !bundled {
            database.load_system_fonts();
        }
        database.set_sans_serif_family(DEFAULT_FAMILY);
        // A fixed locale keeps line breaking identical on every machine.
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), database);
        Self {
            font_system,
            system_fonts_loaded: !bundled,
            images: images::Images::default(),
            show_audio: false,
        }
    }

    /// Whether sounds on slides show as an icon (ADR-0055): on in the
    /// operator's editor and thumbnails, off (the default) for what the
    /// audience sees.
    pub fn set_show_audio(&mut self, show: bool) {
        self.show_audio = show;
    }

    /// Where pictures come from (the library database, a file's own
    /// pictures…). Without one, pictures aren't drawn.
    pub fn set_image_source(&mut self, source: Box<dyn ImageSource>) {
        self.images.set_source(source);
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
        self.render_on(slide, slide_size, width, height, true)
    }

    /// Draws `slide` like [`SlideRenderer::render`] but on a see-through
    /// background, to lay over another image: a prop on screen (ADR-0069).
    pub fn render_overlay(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        self.render_on(slide, slide_size, width, height, false)
    }

    /// The slide split around its moving elements (those `moving` says
    /// yes to: videos, animated pictures), for playing them (ADR-0037,
    /// ADR-0053). Still elements are drawn into images between them, in the
    /// slide's order. Each moving element's background goes into the image
    /// under it and its outline into the one over it. `None` if nothing on
    /// the slide moves.
    ///
    /// Images between moving elements that would show nothing are left
    /// out, so videos side by side cost no images of their own.
    pub fn render_moving(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
        moving: impl Fn(&Element) -> bool,
    ) -> Result<Option<MovingLayers>, RenderError> {
        // Hidden elements (ADR-0063) are drawn nowhere and never played.
        let moving = |element: &Element| !element.hidden() && moving(element);
        if !slide.elements.iter().any(&moving) {
            return Ok(None);
        }
        let placement = Placement::fit(slide_size, width, height);
        let scale = placement.scale;
        // A plain rectangle with the moving element's frame: its
        // background (under it) or its outline (over it).
        let shape = |element: &Element, fill, stroke_width| {
            let outline = element.outline();
            Element::Rectangle(model::Rectangle {
                frame: *element.frame(),
                fill,
                stroke_width,
                stroke_style: outline.stroke_style,
                stroke_color: outline.stroke_color,
                corner_radius: outline.corner_radius,
                class: String::new(),
                hidden: false,
            })
        };
        let shows_nothing = |element: &Element| {
            matches!(element, Element::Rectangle(rectangle)
                if rectangle.fill.alpha == 0 && rectangle.stroke_width == 0)
        };
        let mut draws = Vec::new();
        let mut group: Vec<Element> = Vec::new();
        for element in &slide.elements {
            if !moving(element) {
                group.push(element.clone());
                continue;
            }
            group.push(shape(element, element.outline().fill, 0));
            let first = draws.is_empty();
            if first || !group.iter().all(shows_nothing) {
                let still = Slide {
                    elements: std::mem::take(&mut group),
                    ..slide.clone()
                };
                draws.push(LayerDraw::Still(
                    self.render_on(&still, slide_size, width, height, first)?,
                ));
            }
            group.clear();
            let frame = element.frame();
            draws.push(LayerDraw::Moving {
                element: element.clone(),
                rect: [
                    placement.left + frame.x as f32 * scale,
                    placement.top + frame.y as f32 * scale,
                    frame.width as f32 * scale,
                    frame.height as f32 * scale,
                ],
            });
            group.push(shape(
                element,
                model::Color::transparent(),
                element.outline().stroke_width,
            ));
        }
        if !group.iter().all(shows_nothing) {
            let still = Slide {
                elements: group,
                ..slide.clone()
            };
            draws.push(LayerDraw::Still(
                self.render_on(&still, slide_size, width, height, false)?,
            ));
        }
        Ok(Some(MovingLayers { draws }))
    }

    /// Draws one element alone, filling a `width` x `height` image, on a
    /// transparent background, upright (a turned element's turn is left
    /// out). The slide editor moves this image while an element is
    /// dragged, so it follows the mouse without redrawing the slide.
    pub fn render_element(
        &mut self,
        element: &Element,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        let mut alone = element.clone();
        // A sound's icon is always the same size (ADR-0055).
        if alone.is_icon() {
            let icon = alone.shown_frame();
            *alone.frame_mut() = icon;
        }
        let frame = alone.frame_mut();
        frame.x = 0;
        frame.y = 0;
        frame.rotation = 0;
        let size = SlideSize {
            width: frame.width.max(1),
            height: frame.height.max(1),
        };
        let slide = Slide {
            elements: vec![alone],
            ..Slide::default()
        };
        self.render_on(&slide, size, width, height, false)
    }

    fn render_on(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
        black: bool,
    ) -> Result<RenderedSlide, RenderError> {
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or(RenderError::InvalidSize { width, height })?;
        if black {
            pixmap.fill(tiny_skia::Color::BLACK);
        }

        let placement = Placement::fit(slide_size, width, height);
        let slide_clip = Clip {
            left: placement.left.round() as i32,
            top: placement.top.round() as i32,
            right: (placement.left + slide_size.width as f32 * placement.scale).round() as i32,
            bottom: (placement.top + slide_size.height as f32 * placement.scale).round() as i32,
        };
        // Shapes are clipped to the slide with a mask, made only if needed.
        let mut shape_clip = None;
        for element in &slide.elements {
            // Hidden with the element list's eye (ADR-0063).
            if element.hidden() {
                continue;
            }
            // A turned element (ADR-0060) is drawn upright on its own, then
            // turned onto the slide. Sounds are never turned.
            if element.frame().is_rotated() && !element.is_icon() {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                self.draw_rotated(element, placement, mask.as_ref(), &mut pixmap)?;
                continue;
            }
            // Every element has a background and outline (often none). A
            // picture goes between them: on its background, under its
            // outline.
            let outline = element.outline();
            // A sound is an icon for the operator, nothing for the audience.
            if let Element::Audio(audio) = element {
                if self.show_audio {
                    let mask =
                        shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                    draw_audio_icon(audio.icon_frame(), placement, mask.as_ref(), &mut pixmap);
                }
                continue;
            }
            // A video is drawn as a placeholder here: the output engine
            // plays it between `render_moving`'s images (ADR-0037).
            if let Element::Video(video) = element {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                draw_video_placeholder(
                    video,
                    outline,
                    placement,
                    mask.as_ref(),
                    &mut self.images,
                    &mut pixmap,
                );
                continue;
            }
            // A live picture is a placeholder here too (ADR-0073): only
            // the output engine opens the camera.
            if let Element::LiveInput(live) = element {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                // A sound input is an icon for the operator (ADR-0076),
                // nothing for the audience.
                if live.kind == model::LiveKind::Audio {
                    if self.show_audio {
                        draw_microphone_icon(
                            live.icon_frame(),
                            placement,
                            mask.as_ref(),
                            &mut pixmap,
                        );
                    }
                    continue;
                }
                let line = Outline {
                    fill: model::Color::transparent(),
                    ..outline
                };
                draw_live_placeholder(live, outline, placement, mask.as_ref(), &mut pixmap);
                self.draw_text_box(&live_label(live), placement, slide_clip, &mut pixmap);
                draw_outline(
                    live.frame,
                    line,
                    Form::Box,
                    placement,
                    mask.as_ref(),
                    &mut pixmap,
                );
                continue;
            }
            if let Element::Image(image) = element {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                let background = Outline {
                    stroke_width: 0,
                    ..outline
                };
                draw_outline(
                    image.frame,
                    background,
                    Form::Box,
                    placement,
                    mask.as_ref(),
                    &mut pixmap,
                );
                self.images
                    .draw(image, placement, mask.as_ref(), &mut pixmap);
                let line = Outline {
                    fill: model::Color::transparent(),
                    ..outline
                };
                draw_outline(
                    image.frame,
                    line,
                    Form::Box,
                    placement,
                    mask.as_ref(),
                    &mut pixmap,
                );
                continue;
            }
            if outline.fill.alpha > 0
                || (outline.stroke_width > 0 && outline.stroke_color.alpha > 0)
            {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                draw_outline(
                    *element.frame(),
                    outline,
                    Form::of(element),
                    placement,
                    mask.as_ref(),
                    &mut pixmap,
                );
            }
            if let Element::Text(text_box) = element
                && !text_box.text.is_empty()
            {
                self.draw_text_box(text_box, placement, slide_clip, &mut pixmap);
            }
        }

        Ok(RenderedSlide {
            width,
            height,
            rgba: pixmap.take(),
        })
    }

    /// Draws a turned `element`: upright into an image of its own, which is
    /// then turned about the element's center onto `pixmap`. Its text is
    /// kept inside its box.
    fn draw_rotated(
        &mut self,
        element: &Element,
        placement: Placement,
        mask: Option<&tiny_skia::Mask>,
        pixmap: &mut tiny_skia::Pixmap,
    ) -> Result<(), RenderError> {
        let frame = *element.frame();
        let scale = placement.scale;
        let width = ((frame.width as f32 * scale).round() as u32).max(1);
        let height = ((frame.height as f32 * scale).round() as u32).max(1);
        let upright = self.render_element(element, width, height)?;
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
                | Element::Video(_)
                | Element::Audio(_)
                | Element::LiveInput(_) => 0,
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
            0xFF,
            None,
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
        let frame = text_box.frame;
        let box_width = frame.width as f32 * scale;
        let (mut buffer, text_top) = self.lay_out_box(text_box, scale);
        let left = placement.left + frame.x as f32 * scale;
        let top = placement.top + frame.y as f32 * scale + text_top;
        let color = text_box.style.color;
        let justify_width =
            (text_box.style.alignment == TextAlignment::Justify).then_some(box_width);
        draw_buffer(
            &mut self.font_system,
            &mut buffer,
            pixmap,
            (left.round() as i32, top.round() as i32),
            slide_clip,
            Color::rgb(color.red, color.green, color.blue),
            color.alpha,
            justify_width,
        );
    }

    /// Lays out a text box's text at `scale` (image pixels per slide pixel),
    /// as it is drawn: the laid-out text and how far below the box's top
    /// it starts (vertical alignment).
    fn lay_out_box(&mut self, text_box: &TextBox, scale: f32) -> (Buffer, f32) {
        let box_width = text_box.frame.width as f32 * scale;
        let box_height = text_box.frame.height as f32 * scale;
        let family = self.resolve_family(&text_box.style.font_family);
        let buffer = if text_box.style.autosize {
            self.autosize(text_box, &family, box_width, box_height).1
        } else {
            let size = text_box.style.font_size as f32 * scale;
            self.layout(text_box, &family, size, box_width, Wrap::WordOrGlyph)
        };
        let free_height = box_height - laid_out_height(&buffer);
        let top = match text_box.style.vertical_alignment {
            VerticalAlignment::Top => 0.0,
            VerticalAlignment::Middle => free_height / 2.0,
            VerticalAlignment::Bottom => free_height,
        };
        (buffer, top)
    }

    /// Where a caret can stand in `text_box`'s text, as it is drawn, in
    /// slide pixels (ADR-0018). The slide editor draws its own caret and
    /// selection on the drawn slide with this, so typing looks exactly
    /// like the result.
    pub fn text_geometry(&mut self, text_box: &TextBox) -> TextGeometry {
        let (mut buffer, text_top) = self.lay_out_box(text_box, 1.0);
        buffer.shape_until_scroll(&mut self.font_system, false);
        let frame = text_box.frame;
        let box_width = frame.width as f32;
        // The text as laid out (capitals may change byte lengths), and for
        // each of its character boundaries, the offset in the real text.
        let mut shown = String::new();
        let mut to_original: Vec<(usize, usize)> = Vec::new();
        for (original, c) in text_box.text.char_indices() {
            to_original.push((shown.len(), original));
            if text_box.style.all_caps {
                shown.extend(c.to_uppercase());
            } else {
                shown.push(c);
            }
        }
        to_original.push((shown.len(), text_box.text.len()));
        let original_of = |offset: usize| {
            let index = to_original.partition_point(|(shown_offset, _)| *shown_offset <= offset);
            to_original[index.saturating_sub(1)].1
        };
        let mut line_starts = vec![0];
        line_starts.extend(shown.match_indices('\n').map(|(index, _)| index + 1));

        let justify = text_box.style.alignment == TextAlignment::Justify;
        let mut lines = Vec::new();
        for run in buffer.layout_runs() {
            let base = line_starts.get(run.line_i).copied().unwrap_or(shown.len());
            let stretched = justify.then(|| justified_glyphs(&run, box_width)).flatten();
            let glyphs = stretched.as_deref().unwrap_or(run.glyphs);
            let mut carets: Vec<Caret> = glyphs
                .iter()
                .map(|glyph| Caret {
                    offset: original_of(base + glyph.start),
                    x: frame.x as f32 + glyph.x,
                })
                .collect();
            match glyphs.last() {
                Some(last) => carets.push(Caret {
                    offset: original_of(base + last.end),
                    x: frame.x as f32 + last.x + last.w,
                }),
                None => carets.push(Caret {
                    offset: original_of(base),
                    x: frame.x as f32
                        + match text_box.style.alignment {
                            TextAlignment::Center => box_width / 2.0,
                            TextAlignment::Right => box_width,
                            TextAlignment::Left | TextAlignment::Justify => 0.0,
                        },
                }),
            }
            lines.push(CaretLine {
                top: frame.y as f32 + text_top + run.line_top,
                height: run.line_height,
                carets,
            });
        }
        TextGeometry { lines }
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
    fn autosize(
        &mut self,
        text_box: &TextBox,
        family: &str,
        box_width: f32,
        box_height: f32,
    ) -> (f32, Buffer) {
        // A line can't be taller than the box, nor larger than the box's
        // largest size; nor smaller than its smallest (ADR-0028), even if
        // the text then doesn't fit.
        let style = &text_box.style;
        let mut max_size = ((box_height / LINE_HEIGHT_SCALE).floor() as u32).max(1);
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
            // Justify is laid out like left and stretched when drawn
            // (see `justified_glyphs`): cosmic-text only stretches wrapped
            // lines, and lyrics are lines typed with Enter.
            TextAlignment::Justify => Align::Left,
        };
        let base = text_attrs(&text_box.style, family);
        if text_box.spans.is_empty() {
            buffer.set_text(
                &text_box.shown_text(),
                &base,
                Shaping::Advanced,
                Some(align),
            );
        } else {
            // Styled parts (ADR-0017). Their sizes keep their ratio to the
            // box's size, which Autosize changes.
            let ratio = font_size / text_box.style.font_size.max(1) as f32;
            let pieces = text_box.pieces();
            let families: Vec<String> = pieces
                .iter()
                .map(
                    |(_, span)| match span.and_then(|span| span.font_family.as_deref()) {
                        Some(span_family) => self.resolve_family(span_family),
                        None => family.to_string(),
                    },
                )
                .collect();
            let texts: Vec<String> = pieces
                .iter()
                .map(|(range, _)| {
                    let text = &text_box.text[range.clone()];
                    if text_box.style.all_caps {
                        text.to_uppercase()
                    } else {
                        text.to_string()
                    }
                })
                .collect();
            let rich =
                pieces
                    .iter()
                    .zip(&families)
                    .zip(&texts)
                    .map(|(((_, span), span_family), text)| {
                        let attrs = match span {
                            Some(span) => span_attrs(&text_box.style, span, span_family, ratio),
                            None => base.clone(),
                        };
                        (text.as_str(), attrs)
                    });
            buffer.set_rich_text(rich, &base, Shaping::Advanced, Some(align));
        }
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

/// A font family and the weights it can draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily {
    /// The family's name, such as "Montserrat".
    pub name: String,
    /// The weights it has, among 100, 200, … 900, in order. A variable
    /// font has every weight its weight axis covers; other fonts only the
    /// weights of their own files (Comic Sans: 400 and 700).
    pub weights: Vec<u16>,
}

/// Every font family: the bundled ones first (in [`BUNDLED_FAMILIES`]
/// order), then the ones installed on this computer, sorted. Scans the
/// system fonts and reads each family's weights, which takes a moment:
/// call it off the UI thread.
pub fn font_families() -> Vec<FontFamily> {
    let mut database = fontdb::Database::new();
    fonts::load_bundled(&mut database);
    database.load_system_fonts();
    let faces: Vec<(String, fontdb::ID, fontdb::Weight)> = database
        .faces()
        .filter_map(|face| {
            let (name, _) = face.families.first()?;
            // Names starting with "." are hidden system fonts on macOS.
            (!name.starts_with('.')).then(|| (name.clone(), face.id, face.weight))
        })
        .collect();
    let mut font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), database);

    let mut families: Vec<FontFamily> = Vec::new();
    for (name, id, weight) in faces {
        let face_weights = match font_system.get_font(id, weight) {
            Some(font) => weights_of(&font, weight.0),
            None => continue,
        };
        match families.iter_mut().find(|family| family.name == name) {
            Some(family) => {
                family.weights.extend(face_weights);
                family.weights.sort_unstable();
                family.weights.dedup();
            }
            None => families.push(FontFamily {
                name,
                weights: face_weights,
            }),
        }
    }
    let order = |family: &FontFamily| {
        let bundled = BUNDLED_FAMILIES
            .iter()
            .position(|bundled| *bundled == family.name)
            .unwrap_or(usize::MAX);
        (bundled, family.name.to_lowercase())
    };
    families.sort_by_key(order);
    families
}

/// The weights (100 … 900) one font file can draw: its weight axis's whole
/// range for a variable font, otherwise its own weight (rounded to the
/// nearest hundred).
fn weights_of(font: &cosmic_text::Font, weight: u16) -> Vec<u16> {
    const WEIGHT_AXIS: u32 = u32::from_be_bytes(*b"wght");
    let axis = font
        .as_swash()
        .variations()
        .find(|axis| axis.tag() == WEIGHT_AXIS);
    match axis {
        Some(axis) => (1..=9)
            .map(|step| step * 100)
            .filter(|weight| {
                let weight = f32::from(*weight);
                weight >= axis.min_value() - 0.5 && weight <= axis.max_value() + 0.5
            })
            .collect(),
        None => vec![(((weight + 50) / 100) * 100).clamp(100, 900)],
    }
}

/// The weight nearest to `weight` among `weights` (the lighter one when two
/// are equally near); `weight` itself if `weights` is empty.
pub fn nearest_weight(weights: &[u16], weight: u16) -> u16 {
    weights
        .iter()
        .copied()
        .min_by_key(|candidate| (candidate.abs_diff(weight), *candidate))
        .unwrap_or(weight)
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
        // Opaque here: cosmic-text ignores a color's opacity for letters
        // (but not for underlines), so `draw_buffer` applies it to both.
        .color(Color::rgb(color.red, color.green, color.blue));
    if style.underline {
        attrs = attrs.underline(UnderlineStyle::Single);
    }
    if style.strikethrough {
        attrs = attrs.strikethrough();
    }
    attrs
}

/// Where a caret can stand in a text box, line by line, in slide pixels
/// (see [`SlideRenderer::text_geometry`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextGeometry {
    /// The drawn lines, top to bottom (a wrapped line counts as several).
    pub lines: Vec<CaretLine>,
}

/// One drawn line of a text box.
#[derive(Debug, Clone, PartialEq)]
pub struct CaretLine {
    /// Top of the line.
    pub top: f32,
    /// Its height.
    pub height: f32,
    /// Caret positions along it, left to right.
    pub carets: Vec<Caret>,
}

/// A place a caret can stand: before the character at byte `offset` of the
/// text box's text, at `x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caret {
    /// Byte offset in [`TextBox::text`].
    pub offset: usize,
    /// Left–right position.
    pub x: f32,
}

impl TextGeometry {
    /// The line index and caret for byte `offset`: the first line with a
    /// caret there (else the nearest caret before it).
    fn find(&self, offset: usize) -> Option<(usize, Caret)> {
        let mut best: Option<(usize, Caret)> = None;
        for (line_index, line) in self.lines.iter().enumerate() {
            for caret in &line.carets {
                if caret.offset == offset {
                    return Some((line_index, *caret));
                }
                if caret.offset < offset
                    && best.is_none_or(|(_, found)| caret.offset >= found.offset)
                {
                    best = Some((line_index, *caret));
                }
            }
        }
        best.or_else(|| {
            let line = self.lines.first()?;
            Some((0, *line.carets.first()?))
        })
    }

    /// Where to draw the caret for byte `offset`: its left–right position,
    /// top and height.
    pub fn caret(&self, offset: usize) -> Option<(f32, f32, f32)> {
        let (line_index, caret) = self.find(offset)?;
        let line = &self.lines[line_index];
        Some((caret.x, line.top, line.height))
    }

    /// The byte offset nearest to the point (`x`, `y`): on the line at that
    /// height (the nearest line above or below it), at the nearest caret.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        nearest_caret(self.nearest_line(y)?, x).map(|caret| caret.offset)
    }

    /// The byte offset of the character drawn at the point (`x`, `y`), for
    /// clicks that choose a word or a line: on the line at that height, the
    /// character whose own width covers `x` (the first or last one beside
    /// the line). Unlike [`hit`](Self::hit), the right half of a letter is
    /// still that letter. An empty line gives the line's offset.
    pub fn character_at(&self, x: f32, y: f32) -> Option<usize> {
        let carets = &self.nearest_line(y)?.carets;
        // The last caret is after the last character.
        let characters = &carets[..carets.len().saturating_sub(1).max(1).min(carets.len())];
        characters
            .iter()
            .rev()
            .find(|caret| caret.x <= x)
            .or(characters.first())
            .map(|caret| caret.offset)
    }

    /// The line at height `y`, or the nearest above or below it.
    fn nearest_line(&self, y: f32) -> Option<&CaretLine> {
        self.lines
            .iter()
            .min_by(|a, b| distance_to_line(a, y).total_cmp(&distance_to_line(b, y)))
    }

    /// The offset `lines` lines below (negative: above) `offset`, at about
    /// the same left–right position. `None` past the first or last line.
    pub fn vertical(&self, offset: usize, lines: i32) -> Option<usize> {
        let (line_index, caret) = self.find(offset)?;
        let target = usize::try_from(line_index as i64 + i64::from(lines)).ok()?;
        nearest_caret(self.lines.get(target)?, caret.x).map(|caret| caret.offset)
    }

    /// The first and last offsets of the drawn line holding `offset`.
    pub fn line_ends(&self, offset: usize) -> Option<(usize, usize)> {
        let (line_index, _) = self.find(offset)?;
        let carets = &self.lines[line_index].carets;
        Some((carets.first()?.offset, carets.last()?.offset))
    }

    /// Rectangles (left, top, width, height) covering the text from byte
    /// `start` to `end`, one per drawn line it touches.
    pub fn selection(&self, start: usize, end: usize) -> Vec<(f32, f32, f32, f32)> {
        let (start, end) = (start.min(end), start.max(end));
        if start == end {
            return Vec::new();
        }
        self.lines
            .iter()
            .filter_map(|line| {
                let inside: Vec<&Caret> = line
                    .carets
                    .iter()
                    .filter(|caret| caret.offset >= start && caret.offset <= end)
                    .collect();
                let first = inside.first()?;
                let last = inside.last()?;
                let width = (last.x - first.x).max(0.0);
                // An empty line inside the selection still shows a sliver.
                let width = if width == 0.0 {
                    line.height / 4.0
                } else {
                    width
                };
                (inside.len() > 1 || (first.offset > start && first.offset < end)).then_some((
                    first.x,
                    line.top,
                    width,
                    line.height,
                ))
            })
            .collect()
    }
}

fn distance_to_line(line: &CaretLine, y: f32) -> f32 {
    if y < line.top {
        line.top - y
    } else if y > line.top + line.height {
        y - line.top - line.height
    } else {
        0.0
    }
}

fn nearest_caret(line: &CaretLine, x: f32) -> Option<&Caret> {
    line.carets
        .iter()
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
}

/// Text attributes for a styled part of a text box: the box's `style`
/// with `span`'s settings on top, in `family` (already resolved). The
/// part's size is multiplied by `ratio` (Autosize).
fn span_attrs<'a>(style: &TextStyle, span: &TextSpan, family: &'a str, ratio: f32) -> Attrs<'a> {
    let merged = TextStyle {
        weight: span.weight.unwrap_or(style.weight),
        italic: span.italic.unwrap_or(style.italic),
        underline: span.underline.unwrap_or(style.underline),
        strikethrough: span.strikethrough.unwrap_or(style.strikethrough),
        color: span.color.unwrap_or(style.color),
        ..style.clone()
    };
    let mut attrs = text_attrs(&merged, family);
    if let Some(size) = span.font_size {
        attrs = attrs.metrics(Metrics::relative(
            (size as f32 * ratio).max(1.0),
            LINE_HEIGHT_SCALE,
        ));
    }
    attrs
}

/// Blends the laid-out text into `pixmap` with its top-left corner at
/// `origin`, at `opacity` (0–255). Only pixels inside `clip` (and the
/// pixmap) are drawn. With `justify_width`, every line is stretched to that
/// width (see [`justified_glyphs`]), the last one too (the owner's choice:
/// lyrics look best as an even block).
#[allow(clippy::too_many_arguments)] // All are needed; a struct would only rename them.
fn draw_buffer(
    font_system: &mut FontSystem,
    buffer: &mut Buffer,
    pixmap: &mut tiny_skia::Pixmap,
    origin: (i32, i32),
    clip: Clip,
    color: Color,
    opacity: u8,
    justify_width: Option<f32>,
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

    let callback = |x: i32, y: i32, rect_width: u32, rect_height: u32, color: Color| {
        let alpha = (u32::from(color.a()) * u32::from(opacity) + 127) / 255;
        if alpha == 0 {
            return;
        }
        let source = [color.r(), color.g(), color.b()].map(|channel| {
            // Premultiply.
            (u32::from(channel) * alpha + 127) / 255
        });
        for pixel_y in (top + y).max(clip.top)..(top + y + rect_height as i32).min(clip.bottom) {
            for pixel_x in (left + x).max(clip.left)..(left + x + rect_width as i32).min(clip.right)
            {
                let index = ((pixel_y * width + pixel_x) * 4) as usize;
                let pixel = &mut data[index..index + 4];
                // Source-over blending, premultiplied.
                for (channel, source_channel) in pixel.iter_mut().zip(source) {
                    *channel =
                        (source_channel + (u32::from(*channel) * (255 - alpha) + 127) / 255) as u8;
                }
                pixel[3] = (alpha + (u32::from(pixel[3]) * (255 - alpha) + 127) / 255) as u8;
            }
        }
    };
    buffer.shape_until_scroll(font_system, false);
    let mut renderer = LegacyRenderer {
        font_system,
        cache: &mut glyph_cache,
        callback,
    };
    for run in buffer.layout_runs() {
        let stretched = justify_width.and_then(|width| justified_glyphs(&run, width));
        let glyphs = stretched.as_deref().unwrap_or(run.glyphs);
        let run = LayoutRun {
            line_i: run.line_i,
            text: run.text,
            rtl: run.rtl,
            glyphs,
            decorations: run.decorations,
            line_y: run.line_y,
            line_top: run.line_top,
            line_height: run.line_height,
            line_w: run.line_w,
        };
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, run.line_y), 1.0);
            renderer.glyph(physical, glyph.color_opt.unwrap_or(color));
        }
        render_decoration(&mut renderer, &run, color);
    }
}

/// A line's glyphs spread to fill `width`: the spaces between words are
/// widened equally, so the line reaches both edges. Spaces at the end of
/// the line don't count. `None` when there is nothing to stretch (no
/// spaces, or a right-to-left line).
fn justified_glyphs(run: &LayoutRun<'_>, width: f32) -> Option<Vec<cosmic_text::LayoutGlyph>> {
    if run.rtl {
        return None;
    }
    let is_space = |glyph: &cosmic_text::LayoutGlyph| {
        run.text
            .get(glyph.start..glyph.end)
            .is_some_and(|text| !text.is_empty() && text.chars().all(|c| c == ' ' || c == '\u{a0}'))
    };
    let last_word = run.glyphs.iter().rposition(|glyph| !is_space(glyph))?;
    let spaces = run.glyphs[..last_word]
        .iter()
        .filter(|glyph| is_space(glyph))
        .count();
    let visible = run.glyphs[last_word].x + run.glyphs[last_word].w;
    if spaces == 0 || visible >= width {
        return None;
    }
    let extra = (width - visible) / spaces as f32;
    let mut spaces_before = 0;
    Some(
        run.glyphs
            .iter()
            .map(|glyph| {
                let mut moved = glyph.clone();
                moved.x += extra * spaces_before as f32;
                if is_space(glyph) {
                    moved.w += extra;
                    spaces_before += 1;
                }
                moved
            })
            .collect(),
    )
}

/// A mask that lets drawing through only inside `clip` (the slide).
/// `None` when the slide covers the whole image, so nothing needs clipping.
fn clip_mask(clip: Clip, width: u32, height: u32) -> Option<tiny_skia::Mask> {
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

/// A video where it doesn't play (the editor, thumbnails, the preview):
/// its poster (ADR-0044) on its background, or without a poster a gray box
/// (so its shape shows on black); a play sign; then its outline.
fn draw_video_placeholder(
    video: &model::VideoBox,
    outline: Outline,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    images: &mut images::Images,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let line = Outline {
        fill: model::Color::transparent(),
        ..outline
    };
    let background = Outline {
        stroke_width: 0,
        ..outline
    };
    draw_outline(video.frame, background, Form::Box, placement, mask, pixmap);
    let has_poster = images.draw_poster(video, placement, mask, pixmap);
    if !has_poster {
        let box_color = Outline {
            fill: model::Color::rgb(0x3A, 0x3A, 0x45),
            stroke_width: 0,
            ..outline
        };
        draw_outline(video.frame, box_color, Form::Box, placement, mask, pixmap);
    }
    // The play sign, so a video doesn't look like a picture: a triangle, a
    // third of the box's shorter side; on a poster, on a dark circle so it
    // shows on bright pictures too.
    let scale = placement.scale;
    let left = placement.left + video.frame.x as f32 * scale;
    let top = placement.top + video.frame.y as f32 * scale;
    let width = video.frame.width as f32 * scale;
    let height = video.frame.height as f32 * scale;
    let side = width.min(height) / 3.0;
    let (center_x, center_y) = (left + width / 2.0, top + height / 2.0);
    if has_poster
        && let Some(circle) = tiny_skia::PathBuilder::from_circle(center_x, center_y, side * 0.75)
    {
        pixmap.fill_path(
            &circle,
            &paint(model::Color::rgba(0, 0, 0, 0x90)),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    let mut path = tiny_skia::PathBuilder::new();
    path.move_to(center_x - side * 0.4, center_y - side / 2.0);
    path.line_to(center_x + side * 0.55, center_y);
    path.line_to(center_x - side * 0.4, center_y + side / 2.0);
    path.close();
    if let Some(path) = path.finish() {
        pixmap.fill_path(
            &path,
            &paint(model::Color::rgba(0xFF, 0xFF, 0xFF, 0xB0)),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    draw_outline(video.frame, line, Form::Box, placement, mask, pixmap);
}

/// A live picture where it doesn't play (ADR-0073, ADR-0076): its
/// background, a gray box and its type's symbol above the middle. Its name and outline go
/// on top ([`live_label`]).
fn draw_live_placeholder(
    live: &model::LiveInputBox,
    outline: Outline,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let background = Outline {
        stroke_width: 0,
        ..outline
    };
    draw_outline(live.frame, background, Form::Box, placement, mask, pixmap);
    let box_color = Outline {
        fill: model::Color::rgb(0x3A, 0x3A, 0x45),
        stroke_width: 0,
        ..outline
    };
    draw_outline(live.frame, box_color, Form::Box, placement, mask, pixmap);
    // Its symbol, a third of the box's shorter side, a little above the
    // middle (the name goes under it): a video camera for a camera, a
    // screen on a stand for a display; none before a type is chosen.
    let scale = placement.scale;
    let left = placement.left + live.frame.x as f32 * scale;
    let top = placement.top + live.frame.y as f32 * scale;
    let width = live.frame.width as f32 * scale;
    let height = live.frame.height as f32 * scale;
    let side = width.min(height) / 3.0;
    let (center_x, center_y) = (left + width / 2.0, top + height * 0.42);
    let color = paint(model::Color::rgba(0xFF, 0xFF, 0xFF, 0xB0));
    let fill = |path: Option<tiny_skia::Path>, pixmap: &mut tiny_skia::Pixmap| {
        if let Some(path) = path {
            pixmap.fill_path(
                &path,
                &color,
                tiny_skia::FillRule::EvenOdd,
                tiny_skia::Transform::identity(),
                mask,
            );
        }
    };
    match live.kind {
        model::LiveKind::Video => {
            fill(
                rounded_rectangle(
                    center_x - side * 0.55,
                    center_y - side * 0.32,
                    side * 0.75,
                    side * 0.64,
                    side * 0.08,
                ),
                pixmap,
            );
            let mut cone = tiny_skia::PathBuilder::new();
            cone.move_to(center_x + side * 0.25, center_y - side * 0.08);
            cone.line_to(center_x + side * 0.55, center_y - side * 0.28);
            cone.line_to(center_x + side * 0.55, center_y + side * 0.28);
            cone.line_to(center_x + side * 0.25, center_y + side * 0.08);
            cone.close();
            fill(cone.finish(), pixmap);
        }
        model::LiveKind::Display => {
            // The screen as a frame (its middle left open), then the stand.
            let mut screen = tiny_skia::PathBuilder::new();
            let (half_width, half_height) = (side * 0.55, side * 0.34);
            let edge = side * 0.07;
            let top_y = center_y - half_height - side * 0.1;
            if let Some(outer) = tiny_skia::Rect::from_xywh(
                center_x - half_width,
                top_y,
                half_width * 2.0,
                half_height * 2.0,
            ) {
                screen.push_rect(outer);
            }
            if let Some(inner) = tiny_skia::Rect::from_xywh(
                center_x - half_width + edge,
                top_y + edge,
                half_width * 2.0 - 2.0 * edge,
                half_height * 2.0 - 2.0 * edge,
            ) {
                screen.push_rect(inner);
            }
            fill(screen.finish(), pixmap);
            let stand_top = top_y + half_height * 2.0;
            let mut stand = tiny_skia::PathBuilder::new();
            if let Some(neck) =
                tiny_skia::Rect::from_xywh(center_x - edge, stand_top, edge * 2.0, side * 0.14)
            {
                stand.push_rect(neck);
            }
            if let Some(foot) = tiny_skia::Rect::from_xywh(
                center_x - side * 0.25,
                stand_top + side * 0.14,
                side * 0.5,
                edge,
            ) {
                stand.push_rect(foot);
            }
            fill(stand.finish(), pixmap);
        }
        model::LiveKind::None | model::LiveKind::Audio => {}
    }
}

/// A live sound input's icon (ADR-0076): a dark circle with a white
/// microphone, filling `frame`, like a sound's.
fn draw_microphone_icon(
    frame: model::Frame,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let scale = placement.scale;
    let size = frame.width.min(frame.height) as f32 * scale;
    let left = placement.left + frame.x as f32 * scale;
    let top = placement.top + frame.y as f32 * scale;
    let (center_x, center_y) = (left + size / 2.0, top + size / 2.0);
    if let Some(circle) = tiny_skia::PathBuilder::from_circle(center_x, center_y, size / 2.0) {
        pixmap.fill_path(
            &circle,
            &paint(model::Color::rgba(0x1D, 0x1D, 0x28, 0xE6)),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    let unit = size / 10.0;
    // The head: a capsule above the middle.
    if let Some(head) = rounded_rectangle(
        center_x - 1.2 * unit,
        center_y - 3.2 * unit,
        2.4 * unit,
        4.2 * unit,
        1.2 * unit,
    ) {
        pixmap.fill_path(
            &head,
            &paint(model::Color::WHITE),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
    // The holder (a cup around the head's bottom), the stem and the foot.
    let stroke = tiny_skia::Stroke {
        width: (0.6 * unit).max(1.0),
        line_cap: tiny_skia::LineCap::Round,
        ..tiny_skia::Stroke::default()
    };
    let mut holder = tiny_skia::PathBuilder::new();
    holder.move_to(center_x - 2.1 * unit, center_y - 0.4 * unit);
    holder.quad_to(
        center_x - 2.1 * unit,
        center_y + 2.4 * unit,
        center_x,
        center_y + 2.4 * unit,
    );
    holder.quad_to(
        center_x + 2.1 * unit,
        center_y + 2.4 * unit,
        center_x + 2.1 * unit,
        center_y - 0.4 * unit,
    );
    holder.move_to(center_x, center_y + 2.4 * unit);
    holder.line_to(center_x, center_y + 3.4 * unit);
    holder.move_to(center_x - 1.4 * unit, center_y + 3.4 * unit);
    holder.line_to(center_x + 1.4 * unit, center_y + 3.4 * unit);
    if let Some(holder) = holder.finish() {
        pixmap.stroke_path(
            &holder,
            &paint(model::Color::WHITE),
            &stroke,
            tiny_skia::Transform::identity(),
            mask,
        );
    }
}

/// The name a live picture's placeholder shows under its symbol: its
/// source's, or what is missing.
fn live_label(live: &model::LiveInputBox) -> model::TextBox {
    let missing = match live.kind {
        model::LiveKind::Video => "No Source",
        model::LiveKind::Display => "No Display",
        model::LiveKind::None | model::LiveKind::Audio => "No Input",
    };
    let name = live
        .source
        .as_ref()
        .map_or(missing, |source| source.name.as_str());
    let frame = live.frame;
    let mut label = model::TextBox::filling(
        model::SlideSize {
            width: frame.width.max(1),
            height: frame.height.max(1),
        },
        name,
    );
    label.frame = model::Frame {
        x: frame.x,
        y: frame.y + (frame.height as f32 * 0.62) as i32,
        width: frame.width.max(1),
        height: ((frame.height as f32 * 0.3) as u32).max(1),
        rotation: 0,
    };
    label.style.font_size = (frame.height / 12).min(frame.width / 16).max(1);
    label.style.color = model::Color::rgba(0xFF, 0xFF, 0xFF, 0xB0);
    label
}

/// A sound's icon (ADR-0055): a dark circle with a white speaker and two
/// sound waves, filling `frame`.
fn draw_audio_icon(
    frame: model::Frame,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let scale = placement.scale;
    let size = frame.width.min(frame.height) as f32 * scale;
    let left = placement.left + frame.x as f32 * scale;
    let top = placement.top + frame.y as f32 * scale;
    let (center_x, center_y) = (left + size / 2.0, top + size / 2.0);
    let fill = |path: &tiny_skia::Path, color: model::Color, pixmap: &mut tiny_skia::Pixmap| {
        pixmap.fill_path(
            path,
            &paint(color),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    };
    if let Some(circle) = tiny_skia::PathBuilder::from_circle(center_x, center_y, size / 2.0) {
        fill(&circle, model::Color::rgba(0x1D, 0x1D, 0x28, 0xE6), pixmap);
    }
    // The speaker: a small box and a cone, left of center.
    let unit = size / 10.0;
    let mut speaker = tiny_skia::PathBuilder::new();
    speaker.move_to(center_x - 3.0 * unit, center_y - 1.2 * unit);
    speaker.line_to(center_x - 1.6 * unit, center_y - 1.2 * unit);
    speaker.line_to(center_x + 0.2 * unit, center_y - 3.0 * unit);
    speaker.line_to(center_x + 0.2 * unit, center_y + 3.0 * unit);
    speaker.line_to(center_x - 1.6 * unit, center_y + 1.2 * unit);
    speaker.line_to(center_x - 3.0 * unit, center_y + 1.2 * unit);
    speaker.close();
    if let Some(speaker) = speaker.finish() {
        fill(&speaker, model::Color::WHITE, pixmap);
    }
    // Two sound waves: arcs to the right.
    let stroke = tiny_skia::Stroke {
        width: (0.6 * unit).max(1.0),
        line_cap: tiny_skia::LineCap::Round,
        ..tiny_skia::Stroke::default()
    };
    for radius in [1.6 * unit, 3.0 * unit] {
        let mut wave = tiny_skia::PathBuilder::new();
        let start = (-0.9f32, 0.9f32);
        wave.move_to(
            center_x + 0.6 * unit + radius * start.0.cos(),
            center_y + radius * start.0.sin(),
        );
        wave.quad_to(
            center_x + 0.6 * unit + radius / 0.9f32.cos(),
            center_y,
            center_x + 0.6 * unit + radius * start.1.cos(),
            center_y + radius * start.1.sin(),
        );
        if let Some(wave) = wave.finish() {
            pixmap.stroke_path(
                &wave,
                &paint(model::Color::WHITE),
                &stroke,
                tiny_skia::Transform::identity(),
                mask,
            );
        }
    }
}

/// Draws an element's background (fill), then its outline inside `frame`:
/// a (rounded) box, or with `oval` an ellipse filling the frame.
/// What an element's background and outline are drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Its frame, with rounded corners if it has them.
    Box,
    /// An oval filling its frame (a circle).
    Oval,
    /// A triangle, star or heart filling its frame (ADR-0061).
    Drawn(model::ShapeKind),
}

impl Form {
    fn of(element: &Element) -> Self {
        match element {
            Element::Ellipse(_) => Self::Oval,
            Element::Shape(shape) => Self::Drawn(shape.kind),
            Element::Text(_)
            | Element::Rectangle(_)
            | Element::Image(_)
            | Element::Video(_)
            | Element::Audio(_)
            | Element::LiveInput(_) => Self::Box,
        }
    }
}

fn draw_outline(
    frame: model::Frame,
    outline: Outline,
    form: Form,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let scale = placement.scale;
    let left = placement.left + frame.x as f32 * scale;
    let top = placement.top + frame.y as f32 * scale;
    let width = frame.width as f32 * scale;
    let height = frame.height as f32 * scale;
    let radius = outline.corner_radius as f32 * scale;

    if outline.fill.alpha > 0
        && let Some(path) = shape(left, top, width, height, radius, form)
    {
        pixmap.fill_path(
            &path,
            &paint(outline.fill),
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            mask,
        );
    }

    let stroke_width = outline.stroke_width as f32 * scale;
    if stroke_width <= 0.0 || outline.stroke_color.alpha == 0 {
        return;
    }
    // The outline's center line runs half its width inside the frame, so
    // the whole outline stays inside.
    let half = stroke_width / 2.0;
    let Some(path) = shape(
        left + half,
        top + half,
        width - stroke_width,
        height - stroke_width,
        (radius - half).max(0.0),
        form,
    ) else {
        return;
    };
    let (dash, line_cap) = match outline.stroke_style {
        StrokeStyle::Solid => (None, tiny_skia::LineCap::Butt),
        StrokeStyle::Dashed => (
            tiny_skia::StrokeDash::new(DASH.map(|length| length * stroke_width).to_vec(), 0.0),
            tiny_skia::LineCap::Butt,
        ),
        // Very short dashes with round ends are dots.
        StrokeStyle::Dotted => (
            tiny_skia::StrokeDash::new(vec![0.01, DOT_SPACING * stroke_width], 0.0),
            tiny_skia::LineCap::Round,
        ),
    };
    let stroke = tiny_skia::Stroke {
        width: stroke_width,
        line_cap,
        // A star's sharp points would stick far out with mitered corners.
        line_join: if matches!(form, Form::Drawn(_)) {
            tiny_skia::LineJoin::Round
        } else {
            tiny_skia::LineJoin::Miter
        },
        dash,
        ..tiny_skia::Stroke::default()
    };
    pixmap.stroke_path(
        &path,
        &paint(outline.stroke_color),
        &stroke,
        tiny_skia::Transform::identity(),
        mask,
    );
}

/// The path of `form` filling the box: a box with corners rounded by
/// `radius`, an oval, or a triangle, star or heart. `None` if it has no
/// area.
fn shape(
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    radius: f32,
    form: Form,
) -> Option<tiny_skia::Path> {
    if form == Form::Box {
        return rounded_rectangle(left, top, width, height, radius);
    }
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let kind = match form {
        Form::Drawn(kind) => kind,
        _ => {
            return tiny_skia::PathBuilder::from_oval(tiny_skia::Rect::from_xywh(
                left, top, width, height,
            )?);
        }
    };
    // Drawn in a 0..1 square, then stretched to the box.
    let at = |(x, y): (f32, f32)| (left + x * width, top + y * height);
    let mut path = tiny_skia::PathBuilder::new();
    match kind {
        model::ShapeKind::Triangle => {
            for (index, point) in [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().enumerate() {
                let (x, y) = at(point);
                if index == 0 {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            }
        }
        model::ShapeKind::Star => {
            for (index, (x, y)) in star_points().into_iter().enumerate() {
                let (x, y) = at((x, y));
                if index == 0 {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            }
        }
        model::ShapeKind::Heart => {
            let (x, y) = at(HEART_START);
            path.move_to(x, y);
            for &(first, second, end) in &HEART_CURVES {
                let (x1, y1) = at(first);
                let (x2, y2) = at(second);
                let (x, y) = at(end);
                path.cubic_to(x1, y1, x2, y2, x, y);
            }
        }
    }
    path.close();
    path.finish()
}

/// A five-pointed star's ten corners, one point at the top, stretched to
/// fill a 0..1 square (a regular star is a little wider than tall).
fn star_points() -> [(f32, f32); 10] {
    // The inner corners' distance from the center, for a regular star.
    const INNER: f32 = 0.382;
    let mut points = [(0.0, 0.0); 10];
    for (index, point) in points.iter_mut().enumerate() {
        let radius = if index % 2 == 0 { 1.0 } else { INNER };
        let angle = (-90.0 + index as f32 * 36.0).to_radians();
        *point = (radius * angle.cos(), radius * angle.sin());
    }
    let (min_x, max_x, min_y, max_y) = points.iter().fold(
        (f32::MAX, f32::MIN, f32::MAX, f32::MIN),
        |(min_x, max_x, min_y, max_y), &(x, y)| {
            (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y))
        },
    );
    points.map(|(x, y)| ((x - min_x) / (max_x - min_x), (y - min_y) / (max_y - min_y)))
}

/// A point (x, y) in a 0..1 square.
type Point = (f32, f32);

/// A heart in a 0..1 square: where it starts (its bottom point), then its
/// curves (two control points and an end each), around its left side and
/// back down its right.
const HEART_START: Point = (0.5, 1.0);
const HEART_CURVES: [(Point, Point, Point); 6] = [
    ((0.43, 0.93), (0.0, 0.6), (0.0, 0.3)),
    ((0.0, 0.13), (0.12, 0.0), (0.27, 0.0)),
    ((0.37, 0.0), (0.45, 0.05), (0.5, 0.13)),
    ((0.55, 0.05), (0.63, 0.0), (0.73, 0.0)),
    ((0.88, 0.0), (1.0, 0.13), (1.0, 0.3)),
    ((1.0, 0.6), (0.57, 0.93), (0.5, 1.0)),
];

/// A rectangle path with corners rounded by `radius` (limited to half the
/// shorter side). `None` if it has no area.
fn rounded_rectangle(
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    radius: f32,
) -> Option<tiny_skia::Path> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let radius = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    if radius == 0.0 {
        let rect = tiny_skia::Rect::from_xywh(left, top, width, height)?;
        return Some(tiny_skia::PathBuilder::from_rect(rect));
    }
    // A quarter circle as a cubic curve: control points this far along.
    const KAPPA: f32 = 0.552_284_8;
    let (right, bottom) = (left + width, top + height);
    let handle = radius * (1.0 - KAPPA);
    let mut path = tiny_skia::PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(
        right - handle,
        top,
        right,
        top + handle,
        right,
        top + radius,
    );
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - handle,
        right - handle,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(left + radius, bottom);
    path.cubic_to(
        left + handle,
        bottom,
        left,
        bottom - handle,
        left,
        bottom - radius,
    );
    path.line_to(left, top + radius);
    path.cubic_to(left, top + handle, left + handle, top, left + radius, top);
    path.close();
    path.finish()
}

/// An anti-aliased solid paint.
fn paint(color: model::Color) -> tiny_skia::Paint<'static> {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(color.red, color.green, color.blue, color.alpha);
    paint.anti_alias = true;
    paint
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
    use model::{Frame, Rectangle};

    /// Small size keeps snapshot files tiny while still exercising layout.
    const WIDTH: u32 = 480;
    const HEIGHT: u32 = 270;
    const SIZE: SlideSize = SlideSize::WIDESCREEN;

    /// A slide with `text` in one box filling the slide, with Autosize on
    /// (the way Phase 1 drew every slide, which the old snapshots show).
    fn autosized(text: &str) -> Slide {
        styled(text, |style| style.autosize = true)
    }

    fn render(text: &str) -> RenderedSlide {
        render_slide(&autosized(text))
    }

    fn render_slide(slide: &Slide) -> RenderedSlide {
        SlideRenderer::new()
            .render(slide, SIZE, WIDTH, HEIGHT)
            .expect("valid size")
    }

    /// A slide with one text box filling the slide, in a changed style.
    fn styled(text: &str, change: impl FnOnce(&mut TextStyle)) -> Slide {
        let mut text_box = TextBox::filling(SIZE, text);
        change(&mut text_box.style);
        Slide {
            elements: vec![Element::Text(text_box)],
            ..Slide::default()
        }
    }

    fn rectangle(change: impl FnOnce(&mut Rectangle)) -> Slide {
        let mut rectangle = Rectangle::new_on(SIZE);
        change(&mut rectangle);
        Slide {
            elements: vec![Element::Rectangle(rectangle)],
            ..Slide::default()
        }
    }

    /// A triangle, star or heart filling a 100 x 100 image.
    fn drawn_shape(kind: model::ShapeKind) -> RenderedSlide {
        let mut shape = model::Shape::new_on(SIZE, kind);
        shape.fill = model::Color::WHITE;
        SlideRenderer::new()
            .render_element(&Element::Shape(shape), 100, 100)
            .expect("valid size")
    }

    #[test]
    fn triangles_stars_and_hearts_fill_their_shape() {
        let lit = |image: &RenderedSlide, x: u32, y: u32| pixel(image, x, y)[3] > 128;
        let triangle = drawn_shape(model::ShapeKind::Triangle);
        assert!(lit(&triangle, 50, 50), "the middle");
        assert!(lit(&triangle, 50, 95), "the base");
        assert!(!lit(&triangle, 10, 10), "beside its top point");
        assert!(!lit(&triangle, 90, 10));
        let star = drawn_shape(model::ShapeKind::Star);
        assert!(lit(&star, 50, 50), "the middle");
        assert!(lit(&star, 50, 3), "its top point");
        assert!(!lit(&star, 25, 15), "between two points");
        assert!(!lit(&star, 50, 95), "between its two lower points");
        let heart = drawn_shape(model::ShapeKind::Heart);
        assert!(lit(&heart, 50, 50), "the middle");
        assert!(lit(&heart, 25, 15), "a lobe");
        assert!(!lit(&heart, 50, 5), "the dip between the lobes");
        assert!(!lit(&heart, 5, 95), "beside its bottom point");
    }

    #[test]
    fn hidden_elements_are_drawn_nowhere() {
        let mut slide = rectangle(|rectangle| rectangle.fill = model::Color::WHITE);
        assert!(ink(&render_slide(&slide)) > 0);
        slide.elements[0].set_hidden(true);
        assert_eq!(ink(&render_slide(&slide)), 0, "a hidden element");
        // A hidden video isn't played: nothing on the slide moves.
        let video = model::VideoBox::new_on(
            SIZE,
            model::MediaId::from_hex(&"0f".repeat(16)).expect("hex"),
            1920,
            1080,
        );
        let mut slide = Slide {
            elements: vec![Element::Video(video)],
            ..Slide::default()
        };
        let moving = |element: &Element| matches!(element, Element::Video(_));
        let mut renderer = SlideRenderer::new();
        assert!(
            renderer
                .render_moving(&slide, SIZE, WIDTH, HEIGHT, moving)
                .expect("drawn")
                .is_some()
        );
        slide.elements[0].set_hidden(true);
        assert!(
            renderer
                .render_moving(&slide, SIZE, WIDTH, HEIGHT, moving)
                .expect("drawn")
                .is_none()
        );
    }

    #[test]
    fn a_turned_element_is_drawn_turned() {
        // A wide bar in the middle of the slide, turned a quarter: it
        // stands upright.
        let slide = rectangle(|rectangle| {
            rectangle.frame = Frame {
                x: 760,
                y: 490,
                width: 400,
                height: 100,
                rotation: 90,
            };
        });
        let image = render_slide(&slide);
        let (sx, sy) = (WIDTH as f32 / 1920.0, HEIGHT as f32 / 1080.0);
        let at = |x: f32, y: f32| pixel(&image, (x * sx) as u32, (y * sy) as u32);
        let black = [0, 0, 0, 255];
        assert_ne!(at(960.0, 540.0), black, "the center");
        assert_ne!(at(960.0, 380.0), black, "above: it reaches up now");
        assert_ne!(at(960.0, 700.0), black, "below");
        assert_eq!(at(800.0, 540.0), black, "beside: not across any more");
        assert_eq!(at(1120.0, 540.0), black);
        // The upright box around it, for snapping.
        assert_eq!(
            slide.elements[0].frame().bounds(),
            Frame {
                x: 910,
                y: 340,
                width: 100,
                height: 400,
                rotation: 0,
            }
        );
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
        SlideRenderer::new().fitted_font_sizes(&autosized(text))[0]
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
    fn bundled_families_report_their_weights() {
        let families = font_families();
        let names: Vec<&str> = families.iter().map(|family| family.name.as_str()).collect();
        assert_eq!(&names[..BUNDLED_FAMILIES.len()], BUNDLED_FAMILIES);
        let weights = |name: &str| {
            families
                .iter()
                .find(|family| family.name == name)
                .expect(name)
                .weights
                .clone()
        };
        // Variable fonts: their axis ranges (Montserrat 100–900, Oswald
        // 200–700, Playfair Display 400–900); Bebas Neue has one weight.
        assert_eq!(
            weights("Montserrat"),
            [100, 200, 300, 400, 500, 600, 700, 800, 900]
        );
        assert_eq!(weights("Oswald"), [200, 300, 400, 500, 600, 700]);
        assert_eq!(weights("Playfair Display"), [400, 500, 600, 700, 800, 900]);
        assert_eq!(weights("Bebas Neue"), [400]);
    }

    #[test]
    fn the_nearest_weight_is_picked() {
        assert_eq!(nearest_weight(&[400, 700], 600), 700);
        assert_eq!(nearest_weight(&[400, 700], 500), 400);
        assert_eq!(
            nearest_weight(&[400, 600], 500),
            400,
            "the lighter on a tie"
        );
        assert_eq!(nearest_weight(&[], 300), 300);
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
        let result = SlideRenderer::new().render(&autosized("Hi"), SIZE, 0, 100);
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
    fn autosize_fills_the_box() {
        // One short word: as large as the box's height allows (972 / 1.2),
        // or as wide as it allows, whichever is smaller.
        let short = fitted_size("Hi");
        assert!(short > 300, "{short}");
        assert!(short <= 810, "{short}");
        let verse = "Amazing grace how sweet the sound\nThat saved a wretch like me\n\
                     I once was lost but now am found\nWas blind but now I see\n";
        let long = fitted_size(&verse.repeat(2));
        assert!(long < short / 3, "long {long}, short {short}");
    }

    #[test]
    fn autosize_stays_between_its_smallest_and_largest_size() {
        let fitted = |text: &str, min: Option<u32>, max: Option<u32>| {
            let slide = styled(text, |style| {
                style.autosize = true;
                style.autosize_min = min;
                style.autosize_max = max;
            });
            SlideRenderer::new().fitted_font_sizes(&slide)[0]
        };
        let short = fitted("Hi", None, None);
        assert_eq!(fitted("Hi", None, Some(100)), 100, "capped by the largest");
        assert_eq!(
            fitted("Hi", Some(50), None),
            short,
            "the smallest doesn't shrink it"
        );
        let long = "Many words on many lines\n".repeat(40);
        let free = fitted(&long, None, None);
        assert!(free < 40, "{free}");
        assert_eq!(
            fitted(&long, Some(60), None),
            60,
            "never below the smallest"
        );
        assert_eq!(
            fitted("Hi", Some(90), Some(80)),
            90,
            "the smallest wins a mix-up"
        );
    }

    #[test]
    fn autosize_keeps_typed_lines_unwrapped_when_it_can() {
        let text = "Amazing grace, how sweet the sound\nThat saved a wretch like me";
        let mut renderer = SlideRenderer::new();
        let slide = autosized(text);
        let size = renderer.fitted_font_sizes(&slide)[0];
        let Element::Text(text_box) = &slide.elements[0] else {
            panic!("a text box");
        };
        let buffer = renderer.layout(
            text_box,
            DEFAULT_FAMILY,
            size as f32,
            text_box.frame.width as f32,
            Wrap::Word,
        );
        assert!(!has_wrapped_lines(&buffer), "wrapped at {size}px");
    }

    #[test]
    fn without_autosize_the_size_stays() {
        let slide = styled(&"word ".repeat(200), |_| {});
        assert_eq!(SlideRenderer::new().fitted_font_sizes(&slide), [108]);
    }

    #[test]
    fn autosized_text_stays_inside_the_margins() {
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
        let mut slide = Slide::from_text("Wide words across", SlideSize::STANDARD);
        slide.elements.push(Element::Rectangle(Rectangle {
            frame: Frame {
                x: -500,
                y: 0,
                width: 3000,
                height: 1080,
                rotation: 0,
            },
            ..Rectangle::new_on(SlideSize::STANDARD)
        }));
        let image = SlideRenderer::new()
            .render(&slide, SlideSize::STANDARD, WIDTH, HEIGHT)
            .expect("valid size");
        // A 4:3 slide 270 high is 360 wide: 60-pixel bars on each side.
        assert!(lit(&image).all(|(x, _)| (60..420).contains(&x)));
        assert!(lit(&image).count() > 0);
    }

    #[test]
    fn text_is_clipped_to_the_slide() {
        let mut slide = styled("Overflowing", |_| {});
        slide.elements[0].frame_mut().x = -2000;
        slide.elements[0].frame_mut().width = 6000;
        let image = SlideRenderer::new()
            .render(&slide, SlideSize::STANDARD, WIDTH, HEIGHT)
            .expect("valid size");
        assert!(lit(&image).all(|(x, _)| (60..420).contains(&x)));
    }

    #[test]
    fn text_has_its_color() {
        let slide = styled("Red", |style| style.color = model::Color::rgb(255, 0, 0));
        let image = render_slide(&slide);
        assert!(lit(&image).count() > 0);
        assert!(lit(&image).all(|(x, y)| {
            let [red, green, blue, _] = pixel(&image, x, y);
            red > 0 && green == 0 && blue == 0
        }));
    }

    #[test]
    fn see_through_text_is_dimmer() {
        let solid = render_slide(&styled("Glass", |_| {}));
        let half = render_slide(&styled("Glass", |style| {
            style.color = model::Color::rgba(255, 255, 255, 128);
        }));
        let (solid, half) = (ink(&solid), ink(&half));
        assert!(
            half < solid * 6 / 10 && half > solid * 4 / 10,
            "{half} vs {solid}"
        );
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
    fn justify_stretches_wrapped_lines_to_both_edges() {
        let text = "These words are long enough that they have to wrap onto more than one \
                    line of the slide at this size, so justify shows";
        let rightmost = |alignment| {
            let image = render_slide(&styled(text, |style| style.alignment = alignment));
            // The first line only: the top third of the text.
            let top = lit(&image).map(|(_, y)| y).min().expect("drawn");
            lit(&image)
                .filter(|(_, y)| *y < top + 10)
                .map(|(x, _)| x)
                .max()
                .expect("drawn")
        };
        let left = rightmost(TextAlignment::Left);
        let justified = rightmost(TextAlignment::Justify);
        assert!(justified > left, "{justified} vs {left}");
        // The box ends at 95% of 480 = 456 pixels.
        assert!(justified >= 450, "{justified}");
    }

    #[test]
    fn justify_stretches_typed_lines_too() {
        // Lyrics: every line ends with a typed line break. Every line with
        // a space reaches both edges (5% and 95% of 480 = 24 and 456
        // pixels), the last one too; a single word can't stretch.
        let text = "Amazing grace how sweet\nThat saved a wretch\nlike me\nend";
        let image = render_slide(&styled(text, |style| {
            style.alignment = TextAlignment::Justify
        }));
        let lines = line_extents(&image);
        assert_eq!(lines.len(), 4, "{lines:?}");
        for (left, right) in &lines[..3] {
            assert!((24..32).contains(left), "{lines:?}");
            assert!(*right >= 450, "{lines:?}");
        }
        let (_, word_right) = lines[3];
        assert!(word_right < 200, "one word stays put: {lines:?}");
    }

    #[test]
    fn justified_underlines_follow_the_words() {
        let text = "Amazing grace how sweet\nend";
        let plain = render_slide(&styled(text, |style| {
            style.alignment = TextAlignment::Justify
        }));
        let underlined = render_slide(&styled(text, |style| {
            style.alignment = TextAlignment::Justify;
            style.underline = true;
        }));
        let (_, plain_right) = line_extents(&plain)[0];
        let (_, underline_right) = line_extents(&underlined)[0];
        assert!(
            underline_right >= plain_right - 2,
            "{underline_right} vs {plain_right}"
        );
    }

    /// The leftmost and rightmost lit pixel of each line of text, top to
    /// bottom (lines are separated by fully dark rows).
    fn line_extents(image: &RenderedSlide) -> Vec<(u32, u32)> {
        let mut lines = Vec::new();
        let mut current: Option<(u32, u32)> = None;
        for y in 0..image.height {
            let lit: Vec<u32> = (0..image.width)
                .filter(|&x| pixel(image, x, y)[..3] != [0, 0, 0])
                .collect();
            match (lit.first(), lit.last(), current) {
                (Some(&first), Some(&last), Some((left, right))) => {
                    current = Some((left.min(first), right.max(last)));
                }
                (Some(&first), Some(&last), None) => current = Some((first, last)),
                (None, _, Some(line)) => {
                    lines.push(line);
                    current = None;
                }
                _ => {}
            }
        }
        lines.extend(current);
        lines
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
        assert_eq!(missing, render_slide(&styled("Grace", |_| {})));
    }

    #[test]
    fn text_boxes_have_backgrounds_and_outlines() {
        let plain = render_slide(&styled("Hi", |_| {}));
        let mut slide = styled("Hi", |_| {});
        let Element::Text(text_box) = &mut slide.elements[0] else {
            panic!("a text box");
        };
        text_box.fill = model::Color::rgb(0, 0, 200);
        text_box.stroke_width = 10;
        text_box.stroke_color = model::Color::rgb(255, 0, 0);
        let boxed = render_slide(&slide);
        // The corner of the box (5% in) is the outline's red, the inside
        // (away from the text) the fill's blue.
        assert_eq!(pixel(&boxed, 25, 14)[..3], [255, 0, 0]);
        assert_eq!(pixel(&boxed, 40, 30)[..3], [0, 0, 200]);
        assert_eq!(pixel(&plain, 40, 30)[..3], [0, 0, 0]);
    }

    #[test]
    fn all_caps_draws_capitals() {
        let lower = render_slide(&styled("grace", |_| {}));
        let caps = render_slide(&styled("grace", |style| style.all_caps = true));
        let upper = render_slide(&styled("GRACE", |_| {}));
        assert_ne!(lower, caps);
        assert_eq!(caps, upper);
    }

    #[test]
    fn rectangles_are_filled_with_their_color() {
        let image = render_slide(&rectangle(|_| {}));
        // The middle of the slide is inside the 40% x 30% rectangle.
        assert_eq!(
            pixel(&image, WIDTH / 2, HEIGHT / 2),
            [0x3B, 0x6B, 0xFF, 255]
        );
        assert_eq!(pixel(&image, 5, 5)[..3], [0, 0, 0]);
        // 40% x 30% of the image is lit.
        let area = lit(&image).count() as f32 / (WIDTH * HEIGHT) as f32;
        assert!((0.11..0.13).contains(&area), "{area}");
    }

    #[test]
    fn a_see_through_fill_blends_and_no_fill_draws_nothing() {
        let half = render_slide(&rectangle(|rectangle| {
            rectangle.fill = model::Color::rgba(255, 255, 255, 128);
        }));
        let [red, ..] = pixel(&half, WIDTH / 2, HEIGHT / 2);
        assert!((120..=136).contains(&red), "{red}");
        let none = render_slide(&rectangle(|rectangle| {
            rectangle.fill = model::Color::rgba(255, 255, 255, 0);
        }));
        assert_eq!(lit(&none).count(), 0);
    }

    #[test]
    fn outlines_are_drawn_inside_in_each_style() {
        let outline = |style| {
            render_slide(&rectangle(|rectangle| {
                rectangle.fill = model::Color::rgba(0, 0, 0, 0);
                rectangle.stroke_width = 16;
                rectangle.stroke_style = style;
            }))
        };
        let solid = outline(StrokeStyle::Solid);
        let dashed = outline(StrokeStyle::Dashed);
        let dotted = outline(StrokeStyle::Dotted);
        // The rectangle spans x 144..336 in the image; the outline stays
        // inside it, and the middle stays empty.
        assert!(lit(&solid).all(|(x, _)| (144..336).contains(&x)));
        assert_eq!(pixel(&solid, WIDTH / 2, HEIGHT / 2)[..3], [0, 0, 0]);
        assert!(ink(&solid) > ink(&dashed), "dashes leave gaps");
        assert!(ink(&dashed) > ink(&dotted), "dots are smaller");
        assert!(ink(&dotted) > 0, "dots are drawn");
    }

    #[test]
    fn rounded_corners_cut_off_the_corner_pixels() {
        let square = render_slide(&rectangle(|_| {}));
        let rounded = render_slide(&rectangle(|rectangle| rectangle.corner_radius = 100));
        // The top-left corner of the rectangle in the image is (144, 94).
        assert_ne!(pixel(&square, 145, 95)[..3], [0, 0, 0]);
        assert_eq!(pixel(&rounded, 145, 95)[..3], [0, 0, 0]);
        assert!(ink(&rounded) < ink(&square));
    }

    #[test]
    fn rectangles_are_drawn_in_order() {
        let mut slide = rectangle(|_| {});
        slide.elements.push(Element::Rectangle(Rectangle {
            fill: model::Color::rgb(255, 0, 0),
            ..Rectangle::new_on(SIZE)
        }));
        let image = render_slide(&slide);
        assert_eq!(pixel(&image, WIDTH / 2, HEIGHT / 2), [255, 0, 0, 255]);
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
    fn snapshot_fixed_size_verse() {
        insta::assert_binary_snapshot!(
            ".png",
            encode_png(&render_slide(&styled(
                "Amazing grace, how sweet the sound\nThat saved a wretch like me\n\
                 I once was lost, but now am found\nWas blind, but now I see",
                |style| style.font_size = 80,
            )))
        );
    }

    #[test]
    fn snapshot_autosize_single_line() {
        insta::assert_binary_snapshot!(".png", encode_png(&render("Amazing Grace")));
    }

    /// A title with a smaller, red author line under it (ADR-0017).
    fn title_and_author(change: impl FnOnce(&mut TextBox)) -> Slide {
        let mut text_box = TextBox::filling(SIZE, "Amazing Grace\nJohn Newton");
        text_box.style.font_size = 120;
        text_box.spans = vec![TextSpan {
            start: 14,
            end: 25,
            font_size: Some(40),
            color: Some(model::Color::rgb(0xFF, 0, 0)),
            ..Default::default()
        }];
        change(&mut text_box);
        Slide {
            elements: vec![Element::Text(text_box)],
            ..Slide::default()
        }
    }

    fn red_pixels(image: &RenderedSlide) -> usize {
        lit(image)
            .filter(|&(x, y)| {
                let [red, green, blue, _] = pixel(image, x, y);
                red > 128 && green < 64 && blue < 64
            })
            .count()
    }

    #[test]
    fn a_styled_part_has_its_own_size_and_color() {
        let styled = render_slide(&title_and_author(|_| {}));
        let plain = render_slide(&title_and_author(|text_box| text_box.spans.clear()));
        assert!(red_pixels(&styled) > 0, "the author line is red");
        assert_eq!(red_pixels(&plain), 0);
        assert!(
            ink(&styled) < ink(&plain),
            "the smaller author line uses less ink"
        );
    }

    #[test]
    fn styled_parts_keep_their_ratio_with_autosize() {
        let slide = title_and_author(|text_box| text_box.style.autosize = true);
        let image = render_slide(&slide);
        assert!(red_pixels(&image) > 0);
        assert!(!draws_outside_margins(&image));
    }

    #[test]
    fn vertical_alignment_moves_the_text() {
        let top_row = |alignment: VerticalAlignment| {
            let image = render_slide(&styled("Hello", |style| {
                style.vertical_alignment = alignment;
            }));
            lit(&image).map(|(_, y)| y).min().expect("text is drawn")
        };
        let top = top_row(VerticalAlignment::Top);
        let middle = top_row(VerticalAlignment::Middle);
        let bottom = top_row(VerticalAlignment::Bottom);
        assert!(top < middle && middle < bottom, "{top} {middle} {bottom}");
    }

    #[test]
    fn snapshot_title_with_a_styled_author_line() {
        insta::assert_binary_snapshot!(
            ".png",
            encode_png(&render_slide(&title_and_author(|_| {})))
        );
    }

    fn geometry(text: &str, change: impl FnOnce(&mut TextBox)) -> (TextBox, TextGeometry) {
        let mut text_box = TextBox::filling(SIZE, text);
        text_box.style.font_size = 100;
        change(&mut text_box);
        let geometry = SlideRenderer::new().text_geometry(&text_box);
        (text_box, geometry)
    }

    #[test]
    fn carets_cover_every_character_on_each_line() {
        let (text_box, geometry) = geometry("Hello\nWorld", |_| {});
        assert_eq!(geometry.lines.len(), 2);
        let first = &geometry.lines[0];
        assert_eq!(first.carets.first().map(|caret| caret.offset), Some(0));
        assert_eq!(first.carets.last().map(|caret| caret.offset), Some(5));
        let second = &geometry.lines[1];
        assert_eq!(second.carets.first().map(|caret| caret.offset), Some(6));
        assert_eq!(
            second.carets.last().map(|caret| caret.offset),
            Some(text_box.text.len())
        );
        assert!(second.top >= first.top + first.height - 1.0);
        // Carets run left to right, inside the box.
        for line in &geometry.lines {
            assert!(line.carets.windows(2).all(|pair| pair[0].x <= pair[1].x));
            let frame = text_box.frame;
            assert!(line.carets.iter().all(|caret| {
                caret.x >= frame.x as f32 - 1.0
                    && caret.x <= (frame.x + frame.width as i32) as f32 + 1.0
            }));
        }
    }

    #[test]
    fn up_down_clicks_and_selections_follow_the_drawn_lines() {
        let (_, geometry) = geometry("Hello\nWorld", |_| {});
        // Down from "He|llo" lands near the same spot in "World".
        let below = geometry.vertical(2, 1).expect("a line below");
        assert!((7..=9).contains(&below), "{below}");
        assert_eq!(
            geometry.vertical(2, -1),
            None,
            "nothing above the first line"
        );
        // A click on the second line's left part.
        let line = &geometry.lines[1];
        let hit = geometry
            .hit(line.carets[1].x, line.top + line.height / 2.0)
            .expect("hits");
        assert_eq!(hit, 7);
        // Anywhere on a letter is that letter, its right half too; beside
        // the line, its first or last letter.
        let middle = line.top + line.height / 2.0;
        let (left, right) = (line.carets[1].x, line.carets[2].x);
        for along in [0.05, 0.5, 0.95] {
            let x = left + (right - left) * along;
            assert_eq!(geometry.character_at(x, middle), Some(7), "{along}");
        }
        assert_eq!(geometry.character_at(0.0, middle), Some(6));
        assert_eq!(geometry.character_at(1.0e6, middle), Some(10));
        assert_eq!(geometry.line_ends(8), Some((6, 11)));
        // A selection across the line break covers both lines.
        assert_eq!(geometry.selection(3, 8).len(), 2);
        assert!(geometry.selection(4, 4).is_empty());
    }

    #[test]
    fn capitals_map_back_to_the_typed_text() {
        // "ß" (2 bytes) is drawn as "SS".
        let (text_box, geometry) = geometry("aß", |text_box| text_box.style.all_caps = true);
        let offsets: Vec<usize> = geometry.lines[0]
            .carets
            .iter()
            .map(|caret| caret.offset)
            .collect();
        assert_eq!(offsets.first(), Some(&0));
        assert_eq!(offsets.last(), Some(&text_box.text.len()));
        assert!(
            offsets
                .iter()
                .all(|offset| text_box.text.is_char_boundary(*offset))
        );
    }

    #[test]
    fn the_caret_follows_vertical_alignment() {
        let (top_box, top) = geometry("Hi", |text_box| {
            text_box.style.vertical_alignment = VerticalAlignment::Top;
        });
        let (_, middle) = geometry("Hi", |_| {});
        let top_line = top.caret(0).expect("a caret").1;
        assert!((top_line - top_box.frame.y as f32).abs() < 1.0);
        assert!(middle.caret(0).expect("a caret").1 > top_line);
    }

    /// A stored WebP picture of `width` x `height` pixels in one color.
    fn webp_picture(width: u32, height: u32, color: [u8; 4]) -> model::StoredImage {
        let picture = image::RgbaImage::from_pixel(width, height, image::Rgba(color));
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(&picture, width, height, image::ExtendedColorType::Rgba8)
            .expect("encodes");
        model::StoredImage {
            id: model::ImageId::of(&bytes),
            kind: model::ImageKind::WebP,
            width,
            height,
            bytes,
        }
    }

    /// Measures drawing a slide that a 4K photo fills, at 1920 × 1080: the
    /// first time (the picture is decoded) and again (decoded already).
    /// Slides are drawn ahead of time on a background thread, so this is
    /// how far ahead a slide with a large picture must be prepared; the
    /// crossfade itself only blends finished images. Run by hand, in a
    /// release build, before tagging a phase:
    /// `cargo test --release -p slide-render picture_slide_draw_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, run by hand before tagging"]
    fn picture_slide_draw_time() {
        let (width, height) = (3840, 2160);
        // Photo-like: smooth colors with noise, so it doesn't compress away.
        let photo = image::RgbaImage::from_fn(width, height, |x, y| {
            let noise = ((x * 7919 + y * 104_729) % 23) as u8;
            image::Rgba([
                (x % 256) as u8 ^ noise,
                (y % 256) as u8,
                ((x + y) % 256) as u8,
                255,
            ])
        });
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(&photo, width, height, image::ExtendedColorType::Rgba8)
            .expect("encodes");
        let picture = model::StoredImage {
            id: model::ImageId::of(&bytes),
            kind: model::ImageKind::WebP,
            width,
            height,
            bytes,
        };
        let slide = Slide {
            elements: vec![Element::Image(model::ImageBox::filling(
                SlideSize::WIDESCREEN,
                picture.id.clone(),
            ))],
            ..Slide::default()
        };
        let mut renderer = SlideRenderer::new();
        let pictures = [picture];
        renderer.set_image_source(Box::new(move |id: &model::ImageId| {
            pictures.iter().find(|picture| picture.id == *id).cloned()
        }));
        let timed = |renderer: &mut SlideRenderer| {
            let started = std::time::Instant::now();
            renderer
                .render(&slide, SlideSize::WIDESCREEN, 1920, 1080)
                .expect("draws");
            started.elapsed()
        };
        let first = timed(&mut renderer);
        let again = timed(&mut renderer);
        eprintln!("4K photo slide at 1920x1080: first {first:?} (decoding), again {again:?}");
    }

    fn svg_picture() -> model::StoredImage {
        let bytes = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#0000ff"/></svg>"##.to_vec();
        model::StoredImage {
            id: model::ImageId::of(&bytes),
            kind: model::ImageKind::Svg,
            width: 10,
            height: 10,
            bytes,
        }
    }

    /// Draws `slide` with `pictures` available.
    fn render_with(slide: &Slide, pictures: Vec<model::StoredImage>) -> RenderedSlide {
        let mut renderer = SlideRenderer::new();
        renderer.set_image_source(Box::new(move |id: &model::ImageId| {
            pictures.iter().find(|picture| picture.id == *id).cloned()
        }));
        renderer
            .render(slide, SIZE, WIDTH, HEIGHT)
            .expect("valid size")
    }

    /// A slide with one picture filling its left half.
    fn left_half(picture: &model::StoredImage, change: impl FnOnce(&mut model::ImageBox)) -> Slide {
        let mut image = model::ImageBox::new_on(SIZE, picture.id.clone(), 10, 10);
        image.frame = model::Frame {
            x: 0,
            y: 0,
            width: SIZE.width / 2,
            height: SIZE.height,
            rotation: 0,
        };
        change(&mut image);
        Slide {
            elements: vec![Element::Image(image)],
            ..Slide::default()
        }
    }

    #[test]
    fn an_element_can_be_drawn_alone_on_transparent() {
        let mut rectangle = Rectangle::new_on(SIZE);
        rectangle.fill = model::Color::rgb(255, 0, 0);
        let image = SlideRenderer::new()
            .render_element(&Element::Rectangle(rectangle), 40, 20)
            .expect("draws");
        assert_eq!((image.width, image.height), (40, 20));
        assert_eq!(
            pixel(&image, 20, 10),
            [255, 0, 0, 255],
            "it fills the image"
        );
        let mut outlined = Rectangle::new_on(SIZE);
        outlined.fill = model::Color::transparent();
        outlined.stroke_width = 100;
        let image = SlideRenderer::new()
            .render_element(&Element::Rectangle(outlined), 400, 300)
            .expect("draws");
        assert_eq!(
            pixel(&image, 200, 150)[3],
            0,
            "transparent inside, not black"
        );
    }

    #[test]
    fn live_inputs_are_placeholders_and_a_sound_input_an_icon() {
        let mut live = model::LiveInputBox::new_on(SIZE);
        live.kind = model::LiveKind::Video;
        live.frame = model::Frame {
            x: 0,
            y: 0,
            width: SIZE.width,
            height: SIZE.height,
            rotation: 0,
        };
        let slide = |live: &model::LiveInputBox| Slide {
            elements: vec![Element::LiveInput(live.clone())],
            ..Slide::default()
        };
        let mut renderer = SlideRenderer::new();
        let image = renderer
            .render(&slide(&live), SIZE, 160, 90)
            .expect("draws");
        assert_eq!(
            pixel(&image, 4, 4),
            [0x3A, 0x3A, 0x45, 255],
            "a gray box, not black"
        );
        let symbol = pixel(&image, 75, 38);
        assert!(symbol[0] > 0x80, "the camera symbol: {symbol:?}");
        // The output plays it between the still images (ADR-0073).
        let layers = renderer
            .render_moving(&slide(&live), SIZE, 160, 90, |element| {
                matches!(element, Element::LiveInput(_))
            })
            .expect("draws")
            .expect("it moves");
        assert_eq!(layers.moving().count(), 1);
        // The label names the source, or says what is missing.
        assert_eq!(live_label(&live).text, "No Source");
        live.kind = model::LiveKind::Display;
        assert_eq!(live_label(&live).text, "No Display");
        live.kind = model::LiveKind::None;
        assert_eq!(live_label(&live).text, "No Input");
        live.kind = model::LiveKind::Video;
        live.source = Some(model::InputDevice {
            id: "x".into(),
            name: "Capture Card".into(),
        });
        assert_eq!(live_label(&live).text, "Capture Card");
        // A sound input: an icon for the operator, nothing on the outputs.
        live.kind = model::LiveKind::Audio;
        let image = renderer
            .render(&slide(&live), SIZE, 160, 90)
            .expect("draws");
        assert_eq!(
            pixel(&image, 4, 4),
            [0, 0, 0, 255],
            "nothing for the audience"
        );
        renderer.set_show_audio(true);
        let image = renderer
            .render(&slide(&live), SIZE, 160, 90)
            .expect("draws");
        assert_ne!(pixel(&image, 10, 10), [0, 0, 0, 255], "the operator's icon");
    }

    #[test]
    fn circles_fill_an_ellipse_inside_their_frame() {
        let mut circle = model::Ellipse::new_on(SIZE);
        circle.fill = model::Color::rgb(255, 0, 0);
        let image = SlideRenderer::new()
            .render_element(&Element::Ellipse(circle.clone()), 100, 100)
            .expect("draws");
        assert_eq!(
            pixel(&image, 50, 50),
            [255, 0, 0, 255],
            "filled in the middle"
        );
        assert_eq!(
            pixel(&image, 50, 2),
            [255, 0, 0, 255],
            "touches the top edge"
        );
        assert_eq!(pixel(&image, 3, 3)[3], 0, "the corners stay empty");
        // An outline only: a ring.
        circle.fill = model::Color::transparent();
        circle.stroke_width = 10;
        circle.stroke_color = model::Color::WHITE;
        let image = SlideRenderer::new()
            .render_element(&Element::Ellipse(circle), 100, 100)
            .expect("draws");
        assert_eq!(pixel(&image, 50, 50)[3], 0, "empty inside");
        assert_eq!(pixel(&image, 3, 3)[3], 0, "empty outside");
        assert_eq!(pixel(&image, 50, 1)[3], 255, "the ring at the edge");
    }

    /// A slide: a red rectangle, a video on the left half, then a green
    /// square on top of the video.
    fn video_slide() -> Slide {
        let media = model::MediaId::from_hex(&"ab".repeat(16)).expect("hex");
        let mut video = model::VideoBox::new_on(SIZE, media, 16, 9);
        video.frame = model::Frame {
            x: 0,
            y: 0,
            width: SIZE.width / 2,
            height: SIZE.height,
            rotation: 0,
        };
        let mut red = Rectangle::new_on(SIZE);
        red.frame = model::Frame {
            x: 0,
            y: 0,
            width: SIZE.width,
            height: SIZE.height,
            rotation: 0,
        };
        red.fill = model::Color::rgb(255, 0, 0);
        let mut green = Rectangle::new_on(SIZE);
        green.frame = model::Frame {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            rotation: 0,
        };
        green.fill = model::Color::rgb(0, 255, 0);
        Slide {
            elements: vec![
                Element::Rectangle(red),
                Element::Video(video),
                Element::Rectangle(green),
            ],
            ..Slide::default()
        }
    }

    #[test]
    fn a_video_is_a_placeholder_where_it_cant_play() {
        let image = render_slide(&video_slide());
        // The dark box covers the red behind it; the play sign is white-ish.
        let middle_of_video = pixel(&image, WIDTH / 4, HEIGHT / 2);
        assert!(
            middle_of_video[0] > 150 && middle_of_video[1] > 150,
            "{middle_of_video:?}"
        );
        let corner_of_video = pixel(&image, WIDTH / 2 - 20, HEIGHT - 20);
        assert_eq!(corner_of_video, [0x3A, 0x3A, 0x45, 255], "the dark box");
        assert_eq!(pixel(&image, WIDTH * 3 / 4, HEIGHT / 2), [255, 0, 0, 255]);
    }

    /// Pictures from nowhere, and every video's poster in `poster`.
    struct Posters(model::StoredImage);

    impl ImageSource for Posters {
        fn load(&self, _id: &model::ImageId) -> Option<model::StoredImage> {
            None
        }

        fn poster(&self, _media: &model::MediaId) -> Option<model::StoredImage> {
            Some(self.0.clone())
        }
    }

    #[test]
    fn a_video_with_a_poster_shows_it() {
        let mut renderer = SlideRenderer::new();
        renderer.set_image_source(Box::new(Posters(webp_picture(4, 4, [0, 0, 255, 255]))));
        let image = renderer
            .render(&video_slide(), SIZE, WIDTH, HEIGHT)
            .expect("draws");
        // The blue poster fills the video's box, no gray…
        assert_eq!(pixel(&image, WIDTH / 2 - 20, HEIGHT - 20), [0, 0, 255, 255]);
        // …with the play sign in the middle, so it isn't taken for a picture.
        let middle = pixel(&image, WIDTH / 4, HEIGHT / 2);
        assert!(middle[0] > 150 && middle[1] > 150, "{middle:?}");
        assert_eq!(pixel(&image, WIDTH * 3 / 4, HEIGHT / 2), [255, 0, 0, 255]);
    }

    fn is_video(element: &Element) -> bool {
        matches!(element, Element::Video(_))
    }

    fn still(draw: &LayerDraw) -> &RenderedSlide {
        match draw {
            LayerDraw::Still(image) => image,
            LayerDraw::Moving { .. } => panic!("a still image was expected"),
        }
    }

    #[test]
    fn a_sound_shows_as_an_icon_only_for_the_operator() {
        let media = model::MediaId::from_hex(&"ab".repeat(16)).expect("hex");
        let slide = Slide {
            elements: vec![Element::Audio(model::AudioBox::new_on(SIZE, media))],
            ..Slide::default()
        };
        let middle = (WIDTH / 2, HEIGHT / 2);
        // The audience sees nothing.
        let mut renderer = SlideRenderer::new();
        let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
        assert_eq!(pixel(&image, middle.0, middle.1), [0, 0, 0, 255]);
        // The operator sees the icon.
        renderer.set_show_audio(true);
        let image = renderer.render(&slide, SIZE, WIDTH, HEIGHT).expect("draws");
        let corner = pixel(&image, middle.0 - 6, middle.1);
        assert_ne!(corner, [0, 0, 0, 255], "the icon is drawn");
    }

    #[test]
    fn a_video_slide_splits_into_layers_around_the_video() {
        let layers = SlideRenderer::new()
            .render_moving(&video_slide(), SIZE, WIDTH, HEIGHT, is_video)
            .expect("draws")
            .expect("has a video");
        assert_eq!(layers.draws.len(), 3, "below, the video, above");
        // Below: the red rectangle everywhere, no placeholder.
        let below = still(&layers.draws[0]);
        assert_eq!(pixel(below, WIDTH / 4, HEIGHT / 2), [255, 0, 0, 255]);
        // Above: only the green square, the rest see-through.
        let above = still(&layers.draws[2]);
        assert_eq!(pixel(above, 2, 2), [0, 255, 0, 255]);
        assert_eq!(pixel(above, WIDTH / 4, HEIGHT / 2)[3], 0);
        let [(_, [left, top, width, height])] = layers.moving().collect::<Vec<_>>()[..] else {
            panic!("one moving element");
        };
        assert_eq!((left, top), (0.0, 0.0));
        assert!((width - WIDTH as f32 / 2.0).abs() < 1.0, "{width}");
        assert!((height - HEIGHT as f32).abs() < 1.0, "{height}");
        // No video: no layers.
        let plain = Slide::from_text("Hello", SIZE);
        assert!(
            SlideRenderer::new()
                .render_moving(&plain, SIZE, WIDTH, HEIGHT, is_video)
                .expect("draws")
                .is_none()
        );
    }

    #[test]
    fn many_videos_need_only_the_images_between_them() {
        let media = model::MediaId::from_hex(&"cd".repeat(16)).expect("hex");
        let mut slide = video_slide();
        // Four more videos side by side, then the green square on top.
        let green = slide.elements.pop().expect("the green square");
        for _ in 0..4 {
            slide.elements.push(Element::Video(model::VideoBox::new_on(
                SIZE,
                media.clone(),
                16,
                9,
            )));
        }
        slide.elements.push(green);
        let layers = SlideRenderer::new()
            .render_moving(&slide, SIZE, WIDTH, HEIGHT, is_video)
            .expect("draws")
            .expect("has videos");
        assert_eq!(layers.moving().count(), 5);
        let stills = layers
            .draws
            .iter()
            .filter(|draw| matches!(draw, LayerDraw::Still(_)))
            .count();
        assert_eq!(
            stills, 2,
            "the background and the green square, nothing between"
        );
        assert!(matches!(layers.draws[0], LayerDraw::Still(_)));
        assert!(matches!(layers.draws.last(), Some(LayerDraw::Still(_))));
    }

    #[test]
    fn pictures_fill_their_frame() {
        let red = webp_picture(4, 4, [255, 0, 0, 255]);
        let image = render_with(&left_half(&red, |_| {}), vec![red]);
        assert_eq!(pixel(&image, 10, 135), [255, 0, 0, 255]);
        assert_eq!(pixel(&image, 230, 10), [255, 0, 0, 255]);
        assert_eq!(
            pixel(&image, 300, 135),
            [0, 0, 0, 255],
            "the right half is empty"
        );
    }

    #[test]
    fn drawings_are_drawn_at_their_size() {
        let blue = svg_picture();
        let image = render_with(&left_half(&blue, |_| {}), vec![blue]);
        assert_eq!(pixel(&image, 120, 135), [0, 0, 255, 255]);
    }

    #[test]
    fn a_missing_picture_draws_nothing() {
        let red = webp_picture(4, 4, [255, 0, 0, 255]);
        let image = render_with(&left_half(&red, |_| {}), Vec::new());
        assert_eq!(lit(&image).count(), 0);
    }

    #[test]
    fn rounded_corners_cut_the_picture_and_outlines_go_on_top() {
        let red = webp_picture(4, 4, [255, 0, 0, 255]);
        let slide = left_half(&red, |image| {
            image.corner_radius = 200;
            image.stroke_width = 40;
            image.stroke_color = model::Color::rgb(0, 255, 0);
        });
        let image = render_with(&slide, vec![red]);
        assert_eq!(pixel(&image, 0, 0), [0, 0, 0, 255], "the corner is cut");
        assert_eq!(
            pixel(&image, 2, 135),
            [0, 255, 0, 255],
            "the outline is on top"
        );
        assert_eq!(pixel(&image, 120, 135), [255, 0, 0, 255]);
    }

    #[test]
    fn a_cropped_picture_shows_only_the_part_left() {
        // Red on the left half, blue on the right.
        let mut picture = image::RgbaImage::new(8, 4);
        for (x, _, pixel) in picture.enumerate_pixels_mut() {
            *pixel = if x < 4 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 255])
            };
        }
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(&picture, 8, 4, image::ExtendedColorType::Rgba8)
            .expect("encodes");
        let stored = model::StoredImage {
            id: model::ImageId::of(&bytes),
            kind: model::ImageKind::WebP,
            width: 8,
            height: 4,
            bytes,
        };
        // Its left half cut off (ADR-0077): only blue, all over its box.
        let slide = left_half(&stored, |image| {
            image.crop = model::Crop {
                left: 5000,
                ..model::Crop::NONE
            };
        });
        let image = render_with(&slide, vec![stored]);
        assert_eq!(pixel(&image, 70, 135), [0, 0, 255, 255]);
        assert_eq!(pixel(&image, 150, 135), [0, 0, 255, 255]);
    }

    #[test]
    fn large_pictures_are_shrunk_smoothly() {
        // A fine checkerboard drawn far smaller than it is averages to gray
        // instead of shimmering.
        let mut picture = image::RgbaImage::new(1200, 1200);
        for (x, y, pixel) in picture.enumerate_pixels_mut() {
            *pixel = if (x + y) % 2 == 0 {
                image::Rgba([255, 255, 255, 255])
            } else {
                image::Rgba([0, 0, 0, 255])
            };
        }
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(&picture, 1200, 1200, image::ExtendedColorType::Rgba8)
            .expect("encodes");
        let stored = model::StoredImage {
            id: model::ImageId::of(&bytes),
            kind: model::ImageKind::WebP,
            width: 1200,
            height: 1200,
            bytes,
        };
        let image = render_with(&left_half(&stored, |_| {}), vec![stored]);
        let [red, ..] = pixel(&image, 120, 135);
        assert!((90..=165).contains(&red), "gray, not black or white: {red}");
    }

    #[test]
    fn snapshot_autosize_verse() {
        insta::assert_binary_snapshot!(
            ".png",
            encode_png(&render(
                "Amazing grace, how sweet the sound\nThat saved a wretch like me\n\
                 I once was lost, but now am found\nWas blind, but now I see"
            ))
        );
    }

    #[test]
    fn snapshot_autosize_long_line_wraps() {
        insta::assert_binary_snapshot!(
            ".png",
            encode_png(&render(
                "This single line is far too long to fit across the slide at the \
                 largest size, so it has to wrap onto several lines and shrink"
            ))
        );
    }

    #[test]
    fn snapshot_elements_on_a_4_3_slide() {
        let size = SlideSize::STANDARD;
        let mut slide = Slide::default();
        slide.elements.push(Element::Rectangle(Rectangle {
            frame: Frame {
                x: 40,
                y: 40,
                width: 1360,
                height: 1000,
                rotation: 0,
            },
            fill: model::Color::rgba(0x3B, 0x6B, 0xFF, 0x40),
            stroke_width: 12,
            stroke_style: StrokeStyle::Dashed,
            stroke_color: model::Color::rgb(0x8B, 0x5C, 0xF6),
            corner_radius: 60,
            class: String::new(),
            hidden: false,
        }));
        let mut title = TextBox {
            frame: Frame {
                x: 120,
                y: 100,
                width: 1200,
                height: 260,
                rotation: 0,
            },
            ..TextBox::filling(size, "Montserrat Black")
        };
        title.style.font_family = "Montserrat".into();
        title.style.weight = 900;
        title.style.autosize = true;
        title.style.alignment = TextAlignment::Left;
        slide.elements.push(Element::Text(title));
        let mut body = TextBox {
            frame: Frame {
                x: 120,
                y: 420,
                width: 1200,
                height: 560,
                rotation: 0,
            },
            ..TextBox::filling(
                size,
                "Lora italic, underlined and struck through, justified across the box",
            )
        };
        body.style.font_family = "Lora".into();
        body.style.italic = true;
        body.style.underline = true;
        body.style.strikethrough = true;
        body.style.font_size = 80;
        body.style.alignment = TextAlignment::Justify;
        slide.elements.push(Element::Text(body));
        slide.elements.push(Element::Rectangle(Rectangle {
            frame: Frame {
                x: 1240,
                y: 960,
                width: 120,
                height: 60,
                rotation: 0,
            },
            fill: model::Color::rgba(0, 0, 0, 0),
            stroke_width: 8,
            stroke_style: StrokeStyle::Dotted,
            stroke_color: model::Color::WHITE,
            corner_radius: 30,
            class: String::new(),
            hidden: false,
        }));
        let image = SlideRenderer::new()
            .render(&slide, size, WIDTH, HEIGHT)
            .expect("drawn");
        insta::assert_binary_snapshot!(".png", encode_png(&image));
    }
}
