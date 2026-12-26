//! Drawing a slide.

use crate::fonts::DEFAULT_FAMILY;
use crate::images::ImageSource;
use crate::placeholders::audio::draw_audio_icon;
use crate::placeholders::live_input::{draw_live_placeholder, draw_microphone_icon, live_label};
use crate::placeholders::video::draw_video_placeholder;
use crate::placement::{Clip, Placement, clip_mask};
use crate::shapes::line::draw_line;
use crate::shapes::outline::{Form, draw_outline};
use crate::{fonts, images};
use cosmic_text::{FontSystem, fontdb};
use model::{Element, ImageId, MediaId, Outline, Slide, SlideSize};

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
/// Holds the loaded fonts, so create one and reuse it. Creating one is cheap
/// (no system font scan) but not free. Not shared between threads: give each
/// thread that draws its own renderer.
pub struct SlideRenderer {
    pub(crate) font_system: FontSystem,
    /// True once system fonts have been loaded (they are loaded at most
    /// once, the first time a slide needs one).
    pub(crate) system_fonts_loaded: bool,
    /// The library's fonts folder's files it has (ADR-0002).
    pub(crate) added_fonts: crate::added_fonts::AddedFonts,
    /// Pictures (ADR-0009): where they come from, and the ones already
    /// decoded.
    pub(crate) images: images::Images,
    /// Sounds show as an icon (the operator's editor and thumbnails); the
    /// output and the live preview leave it off (ADR-0012).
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
            added_fonts: crate::added_fonts::AddedFonts::default(),
            images: images::Images::default(),
            show_audio: false,
        }
    }

    /// Creates a renderer with no fonts at all, for where there is no
    /// fonts folder or system fonts: a browser (the web remote). Give it
    /// fonts with [`SlideRenderer::add_font`]; text in a family it lacks
    /// is drawn in [`DEFAULT_FAMILY`], so add that one first.
    pub fn without_fonts() -> Self {
        let mut database = fontdb::Database::new();
        database.set_sans_serif_family(DEFAULT_FAMILY);
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), database);
        Self {
            font_system,
            // There are none to load.
            system_fonts_loaded: true,
            added_fonts: crate::added_fonts::AddedFonts::default(),
            images: images::Images::default(),
            show_audio: false,
        }
    }

    /// Adds a font file's bytes (TrueType, OpenType or a collection).
    pub fn add_font(&mut self, bytes: Vec<u8>) {
        // `db_mut` also forgets cosmic-text's cached font matches.
        self.font_system.db_mut().load_font_data(bytes);
    }

    /// Adds picture `id` already decoded: `width` x `height` RGBA pixels,
    /// not premultiplied. For a browser (the web remote), which decodes
    /// far faster than this crate can in WebAssembly and can shrink the
    /// picture to the size it is drawn. It is drawn instead of the image
    /// source's until let go with [`SlideRenderer::keep_given_pictures`].
    /// False if the pixels don't make that size.
    pub fn give_picture(&mut self, id: ImageId, width: u32, height: u32, rgba: Vec<u8>) -> bool {
        self.images.give_picture(id, width, height, rgba)
    }

    /// Adds video `media`'s poster already decoded, as for
    /// [`SlideRenderer::give_picture`].
    pub fn give_poster(&mut self, media: MediaId, width: u32, height: u32, rgba: Vec<u8>) -> bool {
        self.images.give_poster(media, width, height, rgba)
    }

    /// Lets go of every picture and poster given decoded but these.
    pub fn keep_given_pictures(&mut self, pictures: &[ImageId], posters: &[MediaId]) {
        self.images.keep_given(pictures, posters);
    }

    /// Whether sounds on slides show as an icon (ADR-0012): on in the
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

    /// Looks again for pictures its source didn't have before: the source
    /// has more now (the web remote receives them one at a time).
    pub fn forget_missing_pictures(&mut self) {
        self.images.forget_missing();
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
    /// background, to lay over another image: a prop on screen (ADR-0014).
    pub fn render_overlay(
        &mut self,
        slide: &Slide,
        slide_size: SlideSize,
        width: u32,
        height: u32,
    ) -> Result<RenderedSlide, RenderError> {
        self.render_on(slide, slide_size, width, height, false)
    }

    pub(crate) fn render_on(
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
            // Hidden with the element list's eye (ADR-0005).
            if element.hidden() {
                continue;
            }
            // A turned element (ADR-0005) is drawn upright on its own, then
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
            if let Element::Line(line) = element {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                draw_line(line, placement, mask.as_ref(), &mut pixmap);
                continue;
            }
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
            // plays it between `render_moving`'s images (ADR-0011).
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
            // A live picture is a placeholder here too (ADR-0013): only
            // the output engine opens the camera.
            if let Element::LiveInput(live) = element {
                let mask = shape_clip.get_or_insert_with(|| clip_mask(slide_clip, width, height));
                // A sound input is an icon for the operator (ADR-0013),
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
            if outline.has_fill() || (outline.stroke_width > 0 && outline.stroke_color.alpha > 0) {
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
}

#[cfg(test)]
#[path = "../tests/unit/renderer.rs"]
mod tests;
