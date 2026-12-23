//! Underlines and strikethroughs that follow raised and lowered text
//! (ADR-0005). cosmic-text draws one line per decorated stretch, at the
//! size of its first letter and on the baseline; a stretch running from
//! normal into raised letters then misses the raised ones. Here each part
//! with its own size and level gets its own line, sized by the font's own
//! measures and moved with its letters.

use crate::text::drawing::raised_by;
use cosmic_text::{Color, LayoutGlyph, LayoutRun, Renderer, UnderlineStyle};

/// Draws `run`'s underlines and strikethroughs with `renderer`, in each
/// letter's color or else `default_color`. Only the decorations text
/// boxes use: single underline and strikethrough.
pub(crate) fn render_decorations(
    renderer: &mut impl Renderer,
    run: &LayoutRun<'_>,
    default_color: Color,
) {
    for span in run.decorations {
        let Some(glyphs) = run.glyphs.get(span.glyph_range.clone()) else {
            continue;
        };
        let decoration = &span.data;
        let style = &decoration.text_decoration;
        for part in glyphs.chunk_by(same_level) {
            let Some(first) = part.first() else {
                continue;
            };
            let left = part
                .iter()
                .map(|glyph| glyph.x)
                .fold(f32::INFINITY, f32::min);
            let right = part
                .iter()
                .map(|glyph| glyph.x + glyph.w)
                .fold(f32::NEG_INFINITY, f32::max);
            let width = (right - left) as u32;
            if width == 0 {
                continue;
            }
            let size = first.font_size;
            let baseline = run.line_y + raised_by(first);
            let color = first.color_opt.or(span.color_opt).unwrap_or(default_color);
            let mut line = |offset: f32, thickness: f32, color: Color| {
                let thickness = (thickness * size).max(1.0).ceil();
                let y = baseline - offset * size;
                renderer.rectangle(left as i32, y as i32, width, thickness as u32, color);
            };
            if style.underline != UnderlineStyle::None {
                let metrics = decoration.underline_metrics;
                line(
                    metrics.offset,
                    metrics.thickness,
                    style.underline_color_opt.unwrap_or(color),
                );
            }
            if style.strikethrough {
                let metrics = decoration.strikethrough_metrics;
                line(
                    metrics.offset,
                    metrics.thickness,
                    style.strikethrough_color_opt.unwrap_or(color),
                );
            }
        }
    }
}

/// Whether two letters sit at the same size and level, so one line can
/// run under both.
fn same_level(first: &LayoutGlyph, next: &LayoutGlyph) -> bool {
    first.font_size == next.font_size && raised_by(first) == raised_by(next)
}
