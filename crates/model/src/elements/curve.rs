//! The smooth curve a line takes through its points.

use crate::elements::line::LinePoint;

/// A place, finer than a pixel.
type Place = (f32, f32);

/// One segment between two points: a cubic curve, as its start, two control
/// points and end.
type Segment = [Place; 4];

fn place(point: LinePoint) -> Place {
    (point.x as f32, point.y as f32)
}

/// `from` moved by `to - from`, times `by`.
fn toward(from: Place, to: Place, by: f32) -> Place {
    (from.0 + (to.0 - from.0) * by, from.1 + (to.1 - from.1) * by)
}

fn distance(a: Place, b: Place) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The curves between `points`. At a point between the ends, the line runs
/// along the direction from the point before to the point after, so it has
/// no corner there.
fn segments(points: &[LinePoint]) -> Vec<Segment> {
    let direction = |index: usize| -> Place {
        let (before, after) = (place(points[index - 1]), place(points[index + 1]));
        let length = distance(before, after).max(0.001);
        ((after.0 - before.0) / length, (after.1 - before.1) / length)
    };
    let last = points.len().saturating_sub(1);
    (0..last)
        .map(|index| {
            let (start, end) = (place(points[index]), place(points[index + 1]));
            let reach = distance(start, end) / 3.0;
            let leaving = (index > 0).then(|| {
                let along = direction(index);
                (start.0 + along.0 * reach, start.1 + along.1 * reach)
            });
            let arriving = (index + 1 < last).then(|| {
                let along = direction(index + 1);
                (end.0 - along.0 * reach, end.1 - along.1 * reach)
            });
            // At the line's own ends there is no direction to keep: they
            // bend evenly toward the other side's control point.
            let (leaving, arriving) = match (leaving, arriving) {
                (Some(leaving), Some(arriving)) => (leaving, arriving),
                (None, Some(arriving)) => {
                    let bend = toward(end, arriving, 1.5);
                    (toward(start, bend, 2.0 / 3.0), arriving)
                }
                (Some(leaving), None) => {
                    let bend = toward(start, leaving, 1.5);
                    (leaving, toward(end, bend, 2.0 / 3.0))
                }
                (None, None) => (toward(start, end, 1.0 / 3.0), toward(end, start, 1.0 / 3.0)),
            };
            [start, leaving, arriving, end]
        })
        .collect()
}

/// Where a segment is, `along` (0 to 1) it.
fn at([start, leaving, arriving, end]: Segment, along: f32) -> Place {
    let rest = 1.0 - along;
    let weights = [
        rest * rest * rest,
        3.0 * rest * rest * along,
        3.0 * rest * along * along,
        along * along * along,
    ];
    let mix = |part: fn(Place) -> f32| {
        weights[0] * part(start)
            + weights[1] * part(leaving)
            + weights[2] * part(arriving)
            + weights[3] * part(end)
    };
    (mix(|place| place.0), mix(|place| place.1))
}

/// The curve through `points` as places along it: `steps` pieces between
/// two points, or just the ends of a straight line.
pub(crate) fn sampled(points: &[LinePoint], steps: usize) -> Vec<Place> {
    if points.len() <= 2 {
        return points.iter().copied().map(place).collect();
    }
    let steps = steps.max(1);
    let mut places = vec![place(points[0])];
    for segment in segments(points) {
        places.extend((1..=steps).map(|step| at(segment, step as f32 / steps as f32)));
    }
    places
}

/// How long a line through `places` is.
pub(crate) fn length(places: &[Place]) -> f32 {
    places
        .windows(2)
        .map(|piece| distance(piece[0], piece[1]))
        .sum()
}

/// Where the curve through `points` is closest to `near`, and which segment
/// that is in.
pub(crate) fn closest(points: &[LinePoint], near: Place) -> (usize, Place) {
    const STEPS: usize = 64;
    let mut best = (f32::MAX, (0, near));
    for (index, segment) in segments(points).into_iter().enumerate() {
        for step in 0..STEPS {
            let from = at(segment, step as f32 / STEPS as f32);
            let to = at(segment, (step + 1) as f32 / STEPS as f32);
            let found = closest_on_piece(from, to, near);
            let away = distance(found, near);
            if away < best.0 {
                best = (away, (index, found));
            }
        }
    }
    best.1
}

/// The place on the straight piece from `from` to `to` closest to `near`.
fn closest_on_piece(from: Place, to: Place, near: Place) -> Place {
    let (along_x, along_y) = (to.0 - from.0, to.1 - from.1);
    let squared = along_x * along_x + along_y * along_y;
    if squared <= 0.0 {
        return from;
    }
    let along = ((near.0 - from.0) * along_x + (near.1 - from.1) * along_y) / squared;
    toward(from, to, along.clamp(0.0, 1.0))
}

/// Whether the straight piece from `from` to `to` passes through the box
/// `(left, top, right, bottom)`.
pub(crate) fn piece_touches(
    from: Place,
    to: Place,
    (left, top, right, bottom): (f32, f32, f32, f32),
) -> bool {
    // The part of the piece that is inside, narrowed by each side.
    let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
    for (start, change, low, high) in [
        (from.0, to.0 - from.0, left, right),
        (from.1, to.1 - from.1, top, bottom),
    ] {
        if change == 0.0 {
            if start < low || start > high {
                return false;
            }
            continue;
        }
        let (one, other) = ((low - start) / change, (high - start) / change);
        enters = enters.max(one.min(other));
        leaves = leaves.min(one.max(other));
    }
    enters <= leaves
}
