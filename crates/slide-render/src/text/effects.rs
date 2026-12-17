//! What is drawn around letters: their shadow, and their outline over it.
//! The letters themselves go on top.

use crate::placement::{Clip, clip_mask};
use crate::renderer::SlideRenderer;
use crate::shapes::paths::{gradient_paint, paint};
use crate::text::blur::{blur, enlarge_row, reach, shrink, shrink_factor};
use crate::text::drawing::{draw_buffer, render_lines};
use cosmic_text::{Buffer, Color, Command, FontSystem, PhysicalGlyph, Renderer, SwashCache};
use model::{TextShadow, TextStyle};

impl SlideRenderer {
    /// Draws the shadow and the outline of laid-out text whose top-left
    /// corner is at `origin`. Nothing, at no cost, for a style without.
    #[allow(clippy::too_many_arguments)] // As `draw_buffer`.
    pub(crate) fn draw_effects(
        &mut self,
        style: &TextStyle,
        buffer: &mut Buffer,
        pixmap: &mut tiny_skia::Pixmap,
        origin: (i32, i32),
        clip: Clip,
        scale: f32,
        justify_width: Option<f32>,
    ) {
        let outlined = style.letter_outline.shows();
        if !outlined && !style.shadow.shows() {
            return;
        }
        let outline = outlined
            .then(|| {
                let mut letters = LetterPaths {
                    font_system: &mut self.font_system,
                    cache: SwashCache::new(),
                    path: tiny_skia::PathBuilder::new(),
                };
                render_lines(buffer, justify_width, Color::rgb(0, 0, 0), &mut letters);
                let stroke = tiny_skia::Stroke {
                    // Half of it is under the letters.
                    width: 2.0 * style.letter_outline.width as f32 * scale,
                    line_join: tiny_skia::LineJoin::Round,
                    ..tiny_skia::Stroke::default()
                };
                Some((letters.path.finish()?, stroke))
            })
            .flatten();
        if style.shadow.shows() {
            let text = TextImage {
                buffer,
                outline: outline.as_ref(),
                justify_width,
            };
            text.draw_shadow(
                &mut self.font_system,
                &style.shadow,
                pixmap,
                origin,
                clip,
                scale,
            );
        }
        if let Some((path, stroke)) = &outline {
            let mask = clip_mask(clip, pixmap.width(), pixmap.height());
            pixmap.stroke_path(
                path,
                &paint(style.letter_outline.color),
                stroke,
                tiny_skia::Transform::from_translate(origin.0 as f32, origin.1 as f32),
                mask.as_ref(),
            );
        }
    }
}

/// Text to take the shape of.
struct TextImage<'a> {
    buffer: &'a mut Buffer,
    outline: Option<&'a (tiny_skia::Path, tiny_skia::Stroke)>,
    justify_width: Option<f32>,
}

impl TextImage<'_> {
    /// Draws the shape of the text (with its outline) in the shadow's color,
    /// moved and blurred.
    fn draw_shadow(
        self,
        font_system: &mut FontSystem,
        shadow: &TextShadow,
        pixmap: &mut tiny_skia::Pixmap,
        origin: (i32, i32),
        clip: Clip,
        scale: f32,
    ) {
        let radius = shadow.blur as f32 * scale;
        let reach = reach(radius) as i32;
        let (sin, cos) = (shadow.angle as f32).to_radians().sin_cos();
        let distance = shadow.distance as f32 * scale;
        // Where the text is moved to, to be its own shadow.
        let left = origin.0 + (cos * distance).round() as i32;
        let top = origin.1 + (sin * distance).round() as i32;
        // Only what can show is drawn and blurred.
        let Some(ink) = self.ink() else {
            return;
        };
        let factor = shrink_factor(radius);
        let area = Clip {
            left: (left + ink.left).max(clip.left.max(0)) - reach,
            top: (top + ink.top).max(clip.top.max(0)) - reach,
            right: (left + ink.right).min(clip.right.min(pixmap.width() as i32)) + reach,
            bottom: (top + ink.bottom).min(clip.bottom.min(pixmap.height() as i32)) + reach,
        };
        let sizes = (area.right - area.left, area.bottom - area.top);
        if sizes.0 <= 0 || sizes.1 <= 0 {
            return;
        }
        let width = (sizes.0 as usize).next_multiple_of(factor) as i32;
        let height = (sizes.1 as usize).next_multiple_of(factor) as i32;
        let Some(mut image) = tiny_skia::Pixmap::new(width as u32, height as u32) else {
            return;
        };
        let place = (left - area.left, top - area.top);
        draw_buffer(
            font_system,
            self.buffer,
            &mut image,
            place,
            Clip {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            Color::rgb(0, 0, 0),
            255,
            self.justify_width,
        );
        if let Some((path, stroke)) = self.outline {
            image.stroke_path(
                path,
                &paint(model::Color::BLACK),
                stroke,
                tiny_skia::Transform::from_translate(place.0 as f32, place.1 as f32),
                None,
            );
        }
        let shape: Vec<u8> = image.pixels().iter().map(|pixel| pixel.alpha()).collect();
        drop(image);
        let mut shape = shrink(&shape, width as usize, factor);
        let (width, height) = (width as usize / factor, height as usize / factor);
        blur(&mut shape, width, height, radius / factor as f32);
        // Filled in through a mask the size of the slide's image, which
        // also keeps it on the slide.
        let visible = Clip {
            left: area.left.max(clip.left).max(0),
            top: area.top.max(clip.top).max(0),
            right: area.right.min(clip.right).min(pixmap.width() as i32),
            bottom: area.bottom.min(clip.bottom).min(pixmap.height() as i32),
        };
        let (Some(mut mask), Some(filled)) = (
            tiny_skia::Mask::new(pixmap.width(), pixmap.height()),
            tiny_skia::Rect::from_ltrb(
                visible.left as f32,
                visible.top as f32,
                visible.right as f32,
                visible.bottom as f32,
            ),
        ) else {
            return;
        };
        let stride = pixmap.width() as usize;
        for y in visible.top..visible.bottom {
            let start = y as usize * stride;
            let row = start + visible.left as usize..start + visible.right as usize;
            enlarge_row(
                &shape,
                (width, height),
                factor,
                ((visible.left - area.left) as usize, (y - area.top) as usize),
                &mut mask.data_mut()[row],
            );
        }
        // The gradient runs across the text, wherever it is cut off.
        let across = (
            (left + ink.left) as f32,
            (top + ink.top) as f32,
            (ink.right - ink.left) as f32,
            (ink.bottom - ink.top) as f32,
        );
        pixmap.fill_rect(
            filled,
            &gradient_paint(shadow.color, shadow.gradient, across),
            tiny_skia::Transform::identity(),
            Some(&mask),
        );
    }

    /// Where the text can have ink, from its top-left corner: its lines,
    /// and room around them for slanted letters, tails and the outline.
    /// `None` for no text.
    fn ink(&self) -> Option<Clip> {
        let mut ink: Option<(f32, f32, f32, f32)> = None;
        for run in self.buffer.layout_runs() {
            let size = run
                .glyphs
                .iter()
                .map(|glyph| glyph.font_size)
                .fold(0.0, f32::max);
            let start = run.glyphs.iter().map(|glyph| glyph.x).reduce(f32::min);
            let end = run
                .glyphs
                .iter()
                .map(|glyph| glyph.x + glyph.w)
                .reduce(f32::max);
            let (Some(start), Some(end)) = (start, end) else {
                continue;
            };
            let end = end.max(self.justify_width.unwrap_or(end));
            let room = size / 2.0;
            let line = (
                start - room,
                run.line_y - size - room,
                end + room,
                run.line_y + room,
            );
            ink = Some(ink.map_or(line, |ink| {
                (
                    ink.0.min(line.0),
                    ink.1.min(line.1),
                    ink.2.max(line.2),
                    ink.3.max(line.3),
                )
            }));
        }
        let (left, top, right, bottom) = ink?;
        let around = self.outline.map_or(0.0, |(_, stroke)| stroke.width / 2.0);
        Some(Clip {
            left: (left - around).floor() as i32,
            top: (top - around).floor() as i32,
            right: (right + around).ceil() as i32,
            bottom: (bottom + around).ceil() as i32,
        })
    }
}

/// Collects the shapes of letters, and of the lines under and through
/// them, as one path. Letters that are pictures (emoji) have no shape.
struct LetterPaths<'a> {
    font_system: &'a mut FontSystem,
    cache: SwashCache,
    path: tiny_skia::PathBuilder,
}

impl Renderer for LetterPaths<'_> {
    fn rectangle(&mut self, x: i32, y: i32, width: u32, height: u32, _: Color) {
        if let Some(rect) =
            tiny_skia::Rect::from_xywh(x as f32, y as f32, width as f32, height as f32)
        {
            self.path.push_rect(rect);
        }
    }

    fn glyph(&mut self, glyph: PhysicalGlyph, _: Color) {
        let key = glyph.cache_key;
        let Some(commands) = self.cache.get_outline_commands(self.font_system, key) else {
            return;
        };
        let left = glyph.x as f32 + key.x_bin.as_float();
        let bottom = glyph.y as f32 - key.y_bin.as_float();
        // A font's y points up.
        let at = |x: f32, y: f32| (left + x, bottom - y);
        for command in commands {
            match command {
                Command::MoveTo(to) => {
                    let (x, y) = at(to.x, to.y);
                    self.path.move_to(x, y);
                }
                Command::LineTo(to) => {
                    let (x, y) = at(to.x, to.y);
                    self.path.line_to(x, y);
                }
                Command::QuadTo(control, to) => {
                    let (x1, y1) = at(control.x, control.y);
                    let (x, y) = at(to.x, to.y);
                    self.path.quad_to(x1, y1, x, y);
                }
                Command::CurveTo(first, second, to) => {
                    let (x1, y1) = at(first.x, first.y);
                    let (x2, y2) = at(second.x, second.y);
                    let (x, y) = at(to.x, to.y);
                    self.path.cubic_to(x1, y1, x2, y2, x, y);
                }
                Command::Close => self.path.close(),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text/effects.rs"]
mod tests;
