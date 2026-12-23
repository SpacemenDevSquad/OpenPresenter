//! Drawing text that is laid out.

use crate::placement::Clip;
use crate::text::decorations::render_decorations;
use crate::text::layout::{LOWERED_MARK, RAISED_MARK};
use cosmic_text::{Buffer, Color, FontSystem, LayoutRun, LegacyRenderer, Renderer, SwashCache};

/// Blends the laid-out text into `pixmap` with its top-left corner at
/// `origin`, at `opacity` (0–255). Only pixels inside `clip` (and the
/// pixmap) are drawn. With `justify_width`, every line is stretched to that
/// width (see [`justified_glyphs`]), the last one too (the owner's choice:
/// lyrics look best as an even block).
#[allow(clippy::too_many_arguments)] // All are needed; a struct would only rename them.
pub(crate) fn draw_buffer(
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
    render_lines(buffer, justify_width, color, &mut renderer);
}

/// Gives every letter and line of decoration (underline, strikethrough) of
/// the laid-out text to `renderer`, with the lines stretched to
/// `justify_width` if there is one.
pub(crate) fn render_lines(
    buffer: &Buffer,
    justify_width: Option<f32>,
    color: Color,
    renderer: &mut impl Renderer,
) {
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
            let physical = glyph.physical((0.0, run.line_y + raised_by(glyph)), 1.0);
            renderer.glyph(physical, glyph.color_opt.unwrap_or(color));
        }
        render_decorations(renderer, &run, color);
    }
}

/// How far down a glyph is moved: raised text goes up by most of its
/// own (small) height, lowered text down a little, below the line.
pub(crate) fn raised_by(glyph: &cosmic_text::LayoutGlyph) -> f32 {
    match glyph.metadata {
        RAISED_MARK => -glyph.font_size * 0.65,
        LOWERED_MARK => glyph.font_size * 0.3,
        _ => 0.0,
    }
}

/// A line's glyphs spread to fill `width`: the spaces between words are
/// widened equally, so the line reaches both edges. Spaces at the end of
/// the line don't count. `None` when there is nothing to stretch (no
/// spaces, or a right-to-left line).
pub(crate) fn justified_glyphs(
    run: &LayoutRun<'_>,
    width: f32,
) -> Option<Vec<cosmic_text::LayoutGlyph>> {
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

#[cfg(test)]
#[path = "../../tests/unit/text/drawing.rs"]
mod tests;
