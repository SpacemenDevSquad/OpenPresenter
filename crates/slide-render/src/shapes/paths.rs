//! The paths of the shapes.

use crate::shapes::outline::Form;

/// The path of `form` filling the box: a box with corners rounded by
/// `radius`, an oval, or a triangle, star or heart. `None` if it has no
/// area.
pub(crate) fn shape(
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
pub(crate) fn rounded_rectangle(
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
pub(crate) fn paint(color: model::Color) -> tiny_skia::Paint<'static> {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(color.red, color.green, color.blue, color.alpha);
    paint.anti_alias = true;
    paint
}

#[cfg(test)]
#[path = "../../tests/unit/shapes/paths.rs"]
mod tests;
