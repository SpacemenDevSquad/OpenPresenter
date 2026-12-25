//! Laying text out in its box.

use crate::placement::{Clip, Placement};
use crate::renderer::SlideRenderer;
use crate::text::drawing::draw_buffer;
use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, Metrics, Shaping, Style, UnderlineStyle, Weight, Wrap,
};
use model::{TextAlignment, TextBox, TextRaise, TextSpan, TextStyle, VerticalAlignment};

/// Line height as a multiple of the font size.
pub(crate) const LINE_HEIGHT_SCALE: f32 = 1.2;

/// Line height as a multiple of the font size, with the style's line
/// spacing.
pub(crate) fn line_height(style: &TextStyle) -> f32 {
    LINE_HEIGHT_SCALE * style.line_spacing.max(1) as f32 / 100.0
}

impl SlideRenderer {
    /// Lays out and draws one text box.
    pub(crate) fn draw_text_box(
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
        let origin = (left.round() as i32, top.round() as i32);
        self.draw_effects(
            &text_box.style,
            &mut buffer,
            pixmap,
            origin,
            slide_clip,
            scale,
            justify_width,
        );
        draw_buffer(
            &mut self.font_system,
            &mut buffer,
            pixmap,
            origin,
            slide_clip,
            Color::rgb(color.red, color.green, color.blue),
            color.alpha,
            justify_width,
        );
    }

    /// Lays out a text box's text at `scale` (image pixels per slide pixel),
    /// as it is drawn: the laid-out text and how far below the box's top
    /// it starts (vertical alignment).
    pub(crate) fn lay_out_box(&mut self, text_box: &TextBox, scale: f32) -> (Buffer, f32) {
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

    /// Lays out a text box's text in its style, in lines no wider than
    /// `box_width`.
    pub(crate) fn layout(
        &mut self,
        text_box: &TextBox,
        family: &str,
        font_size: f32,
        box_width: f32,
        wrap: Wrap,
    ) -> Buffer {
        let metrics = Metrics::relative(font_size, line_height(&text_box.style));
        // cosmic-text can't shape even an empty line without a single font
        // (a renderer made `without_fonts` and given none): no lines then.
        if self.font_system.db().is_empty() {
            return Buffer::new_empty(metrics);
        }
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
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
        // Every piece gets its own metrics: cosmic-text makes a line as tall
        // as its tallest piece that has them, ignoring the rest, so a line
        // with only a small or lowered piece would otherwise be squeezed.
        let base = raised(
            text_attrs(&text_box.style, family)
                .metrics(Metrics::relative(font_size, line_height(&text_box.style))),
            text_box.style.raise,
            font_size,
            &text_box.style,
        );
        if text_box.spans.is_empty() {
            buffer.set_text(
                &text_box.shown_text(),
                &base,
                Shaping::Advanced,
                Some(align),
            );
        } else {
            // Styled parts (ADR-0005). Their sizes keep their ratio to the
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
}

/// How much smaller raised and lowered text is.
pub(crate) const RAISED_SIZE: f32 = 0.6;

/// Tells drawing which glyphs to move up or down (`Attrs::metadata`).
pub(crate) const RAISED_MARK: usize = 1;
pub(crate) const LOWERED_MARK: usize = 2;

/// `attrs` made small and marked to be moved up or down when drawn, if
/// `raise` says so. `size` is the text's size before shrinking.
fn raised<'a>(attrs: Attrs<'a>, raise: TextRaise, size: f32, style: &TextStyle) -> Attrs<'a> {
    let mark = match raise {
        TextRaise::Normal => return attrs,
        TextRaise::Raised => RAISED_MARK,
        TextRaise::Lowered => LOWERED_MARK,
    };
    // Smaller letters, but the line keeps the height of full-size text.
    attrs
        .metrics(Metrics::new(
            (size * RAISED_SIZE).max(1.0),
            size.max(1.0) * line_height(style),
        ))
        .metadata(mark)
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
    let size = span.font_size.unwrap_or(style.font_size) as f32 * ratio;
    let attrs =
        text_attrs(&merged, family).metrics(Metrics::relative(size.max(1.0), line_height(style)));
    raised(attrs, span.raise.unwrap_or(style.raise), size, style)
}

/// Width of the widest laid-out line.
pub(crate) fn max_line_width(buffer: &Buffer) -> f32 {
    buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0, f32::max)
}

/// Total height of all laid-out lines.
pub(crate) fn laid_out_height(buffer: &Buffer) -> f32 {
    buffer
        .layout_runs()
        .map(|run| run.line_top + run.line_height)
        .fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "../../tests/unit/text/layout.rs"]
mod tests;
