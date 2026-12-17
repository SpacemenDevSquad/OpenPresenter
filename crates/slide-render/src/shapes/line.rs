//! Lines: straight or curved, with or without arrowheads.

use crate::placement::Placement;
use crate::shapes::outline::pattern;
use crate::shapes::paths::paint;
use model::Line;
use std::fmt::Write;

/// Straight pieces between two points of a curved line: enough to look
/// smooth on a 4K display.
const STEPS: usize = 64;

/// Draws a line.
pub(crate) fn draw_line(
    line: &Line,
    placement: Placement,
    mask: Option<&tiny_skia::Mask>,
    pixmap: &mut tiny_skia::Pixmap,
) {
    let Some(shape) = line_shape(line) else {
        return;
    };
    let scale = placement.scale;
    let transform = tiny_skia::Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        placement.left + line.frame.x as f32 * scale,
        placement.top + line.frame.y as f32 * scale,
    );
    pixmap.fill_path(
        &shape,
        &paint(line.stroke_color),
        tiny_skia::FillRule::Winding,
        transform,
        mask,
    );
}

/// The shape a line fills (its dashes and arrowheads included), as SVG path
/// commands from its frame's corner, in slide pixels. The slide editor shows
/// it while a point is dragged, without waiting for a drawing. Filled with
/// the nonzero rule, it looks as the slide does.
pub fn line_commands(line: &Line) -> String {
    use tiny_skia::PathSegment;
    let mut commands = String::new();
    let Some(shape) = line_shape(line) else {
        return commands;
    };
    for segment in shape.segments() {
        // Writing to a string can't fail.
        let _ = match segment {
            PathSegment::MoveTo(to) => write!(commands, "M{:.2} {:.2}", to.x, to.y),
            PathSegment::LineTo(to) => write!(commands, "L{:.2} {:.2}", to.x, to.y),
            PathSegment::QuadTo(control, to) => write!(
                commands,
                "Q{:.2} {:.2} {:.2} {:.2}",
                control.x, control.y, to.x, to.y
            ),
            PathSegment::CubicTo(first, second, to) => write!(
                commands,
                "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                first.x, first.y, second.x, second.y, to.x, to.y
            ),
            PathSegment::Close => write!(commands, "Z"),
        };
    }
    commands
}

/// The outline of everything a line draws, from its frame's corner. `None`
/// if there is nothing to draw.
fn line_shape(line: &Line) -> Option<tiny_skia::Path> {
    if line.stroke_color.alpha == 0 {
        return None;
    }
    let width = line.stroke_width.max(1) as f32;
    let mut places = line.curve(STEPS);
    let head = line.arrow_length();
    let mut shape = tiny_skia::PathBuilder::new();
    // The line stops inside each arrowhead, or its flat end would show
    // beside the tip.
    if line.end_arrow {
        add_arrowhead(&mut shape, &mut places, head, line.arrow_half_width());
    }
    if line.start_arrow {
        places.reverse();
        add_arrowhead(&mut shape, &mut places, head, line.arrow_half_width());
        places.reverse();
    }
    let mut path = tiny_skia::PathBuilder::new();
    for (index, &(x, y)) in places.iter().enumerate() {
        if index == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    if let Some(path) = path.finish() {
        let (dash, line_cap) = pattern(line.stroke_style, width);
        let dashed = match &dash {
            Some(dash) => path.dash(dash, 1.0),
            None => Some(path),
        };
        let stroke = tiny_skia::Stroke {
            width,
            line_cap,
            line_join: tiny_skia::LineJoin::Round,
            ..tiny_skia::Stroke::default()
        };
        // Finer than the slide's pixels, for displays that have more.
        if let Some(stroked) = dashed.and_then(|path| path.stroke(&stroke, 4.0)) {
            shape.push_path(&stroked);
        }
    }
    shape.finish()
}

/// Adds an arrowhead at the last of `places`, pointing the way the line
/// arrives there, and shortens the line to end inside it.
fn add_arrowhead(
    shape: &mut tiny_skia::PathBuilder,
    places: &mut Vec<(f32, f32)>,
    length: f32,
    half_width: f32,
) {
    let Some(&tip) = places.last() else {
        return;
    };
    let base = place_before_end(places, length);
    let reach = (tip.0 - base.0).hypot(tip.1 - base.1);
    if reach < 0.01 {
        return;
    }
    let along = ((tip.0 - base.0) / reach, (tip.1 - base.1) / reach);
    let base = (tip.0 - along.0 * length, tip.1 - along.1 * length);
    let side = (-along.1 * half_width, along.0 * half_width);
    // Round the same way as a stroke's outline: where the two lie over each
    // other they add up, instead of cutting a hole.
    shape.move_to(tip.0, tip.1);
    shape.line_to(base.0 + side.0, base.1 + side.1);
    shape.line_to(base.0 - side.0, base.1 - side.1);
    shape.close();
    let end = place_before_end(places, length * 0.75);
    shorten(places, length * 0.75);
    places.push(end);
}

/// The place `length` before the end of a line through `places` (its start,
/// if it is shorter).
fn place_before_end(places: &[(f32, f32)], length: f32) -> (f32, f32) {
    let mut left = length;
    for piece in places.windows(2).rev() {
        let (from, to) = (piece[0], piece[1]);
        let size = (to.0 - from.0).hypot(to.1 - from.1);
        if size >= left && size > 0.0 {
            let part = left / size;
            return (to.0 + (from.0 - to.0) * part, to.1 + (from.1 - to.1) * part);
        }
        left -= size;
    }
    places.first().copied().unwrap_or_default()
}

/// Drops the places within `length` of the end (never the first).
fn shorten(places: &mut Vec<(f32, f32)>, length: f32) {
    let mut left = length;
    while let [.., from, to] = places.as_slice() {
        let size = (to.0 - from.0).hypot(to.1 - from.1);
        places.pop();
        if size >= left {
            return;
        }
        left -= size;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shapes/line.rs"]
mod tests;
