//! Outlines.

use crate::placement::Placement;
use crate::shapes::paths::{gradient_paint, paint, shape};
use model::{Element, Outline, StrokeStyle};

/// Length of one dash of a dashed outline, and the gap after it, in
/// outline widths.
const DASH: [f32; 2] = [3.0, 2.0];

/// How far apart the dots of a dotted outline are, in outline widths.
const DOT_SPACING: f32 = 2.0;

/// What an element's background and outline are drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// Its frame, with rounded corners if it has them.
    Box,
    /// An oval filling its frame (a circle).
    Oval,
    /// A triangle, star or heart filling its frame (ADR-0005).
    Drawn(model::ShapeKind),
}

impl Form {
    pub(crate) fn of(element: &Element) -> Self {
        match element {
            Element::Ellipse(_) => Self::Oval,
            Element::Shape(shape) => Self::Drawn(shape.kind),
            Element::Text(_)
            | Element::Rectangle(_)
            | Element::Image(_)
            | Element::Video(_)
            | Element::Audio(_)
            | Element::LiveInput(_)
            // Drawn on its own (`shapes/line.rs`), never as an outline.
            | Element::Line(_) => Self::Box,
        }
    }
}

/// Draws an element's background (fill), then its outline inside `frame`,
/// as `form`.
pub(crate) fn draw_outline(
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

    if outline.has_fill()
        && let Some(path) = shape(left, top, width, height, radius, form)
    {
        pixmap.fill_path(
            &path,
            &gradient_paint(outline.fill, outline.gradient, (left, top, width, height)),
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
    let (dash, line_cap) = pattern(outline.stroke_style, stroke_width);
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

/// The dashes of a `style` (none for a solid line) `stroke_width` wide, and
/// the shape of their ends.
pub(crate) fn pattern(
    style: StrokeStyle,
    stroke_width: f32,
) -> (Option<tiny_skia::StrokeDash>, tiny_skia::LineCap) {
    match style {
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
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shapes/outline.rs"]
mod tests;
