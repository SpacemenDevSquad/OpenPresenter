//! Snapping while moving and resizing elements (Phase 10, ADR-0006).
//!
//! As in Keynote and PowerPoint: an element's edges and center snap to the
//! slide's edges and center lines and to other elements' edges and centers,
//! once within a few screen pixels, and guide lines show what it snapped
//! to. Everything here is in slide pixels and has no UI: the editor turns
//! the screen distance into slide pixels and draws the guides.

use model::Frame;

/// How close (in screen pixels) an edge or center has to come to snap.
pub(in crate::controller) const SNAP_DISTANCE: f32 = 6.0;

/// A line something can snap to: where it is across one axis, and how far
/// it reaches along the other (for its guide).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::controller) struct Target {
    /// Where the line is (x for a vertical line, y for a horizontal one).
    pub at: i32,
    /// Where it starts and ends along the other axis.
    pub from: i32,
    pub to: i32,
}

/// A guide to show: a line at `at`, from `from` to `to` along the other
/// axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::controller) struct Guide {
    /// A vertical line (at an x), or a horizontal one (at a y).
    pub vertical: bool,
    pub at: i32,
    pub from: i32,
    pub to: i32,
}

/// The lines to snap to: the slide's edges and center lines, and every
/// other element's edges and centers. `vertical` lines are x positions,
/// the others y positions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::controller) struct Targets {
    pub vertical: Vec<Target>,
    pub horizontal: Vec<Target>,
}

impl Targets {
    /// The slide's (`width` x `height`) and `others`' edges and centers.
    pub fn new(width: u32, height: u32, others: impl IntoIterator<Item = Frame>) -> Self {
        let (width, height) = (width as i32, height as i32);
        let mut targets = Self::default();
        for at in [0, width / 2, width] {
            targets.vertical.push(Target {
                at,
                from: 0,
                to: height,
            });
        }
        for at in [0, height / 2, height] {
            targets.horizontal.push(Target {
                at,
                from: 0,
                to: width,
            });
        }
        for frame in others {
            let (left, top) = (frame.x, frame.y);
            let (right, bottom) = (left + frame.width as i32, top + frame.height as i32);
            for at in [left, left + frame.width as i32 / 2, right] {
                targets.vertical.push(Target {
                    at,
                    from: top,
                    to: bottom,
                });
            }
            for at in [top, top + frame.height as i32 / 2, bottom] {
                targets.horizontal.push(Target {
                    at,
                    from: left,
                    to: right,
                });
            }
        }
        targets
    }
}

/// The closest target to any of `lines` within `distance`: how far to
/// shift so they meet.
fn closest(lines: &[i32], targets: &[Target], distance: f32) -> Option<i32> {
    let mut best: Option<i32> = None;
    for &line in lines {
        for target in targets {
            let shift = target.at - line;
            if (shift.abs() as f32) <= distance && best.is_none_or(|best| shift.abs() < best.abs())
            {
                best = Some(shift);
            }
        }
    }
    best
}

/// The guides for `lines` (after snapping) that sit exactly on a target,
/// reaching over both the target's extent and `span` (the moving frame's
/// extent along the other axis).
fn guides_for(lines: &[i32], targets: &[Target], span: (i32, i32), vertical: bool) -> Vec<Guide> {
    let mut guides: Vec<Guide> = Vec::new();
    for target in targets {
        if !lines.contains(&target.at) {
            continue;
        }
        let guide = Guide {
            vertical,
            at: target.at,
            from: target.from.min(span.0),
            to: target.to.max(span.1),
        };
        // One line per position, as long as all its targets together.
        match guides.iter_mut().find(|known| known.at == guide.at) {
            Some(known) => {
                known.from = known.from.min(guide.from);
                known.to = known.to.max(guide.to);
            }
            None => guides.push(guide),
        }
    }
    guides
}

/// Snaps a moving frame (the box around everything being moved): its
/// left, center and right to the vertical targets and its top, center and
/// bottom to the horizontal ones, each axis on its own. Returns how far to
/// shift it, and the guides to show there.
pub(in crate::controller) fn snap_move(
    moving: Frame,
    targets: &Targets,
    distance: f32,
) -> ((i32, i32), Vec<Guide>) {
    let xs = |frame: Frame| {
        [
            frame.x,
            frame.x + frame.width as i32 / 2,
            frame.x + frame.width as i32,
        ]
    };
    let ys = |frame: Frame| {
        [
            frame.y,
            frame.y + frame.height as i32 / 2,
            frame.y + frame.height as i32,
        ]
    };
    let dx = closest(&xs(moving), &targets.vertical, distance).unwrap_or(0);
    let dy = closest(&ys(moving), &targets.horizontal, distance).unwrap_or(0);
    let moved = Frame {
        x: moving.x + dx,
        y: moving.y + dy,
        ..moving
    };
    let mut guides = guides_for(
        &xs(moved),
        &targets.vertical,
        (moved.y, moved.y + moved.height as i32),
        true,
    );
    guides.extend(guides_for(
        &ys(moved),
        &targets.horizontal,
        (moved.x, moved.x + moved.width as i32),
        false,
    ));
    ((dx, dy), guides)
}

/// Which edges a resize handle moves (as the editor reports them: 1 left,
/// 2 right, 4 top, 8 bottom).
const LEFT: i32 = 1;
const RIGHT: i32 = 2;
const TOP: i32 = 4;
const BOTTOM: i32 = 8;

/// Snaps the edges a resize moves (`edges`) to the targets; the other edges
/// stay. Returns the snapped frame, and the guides to show.
pub(in crate::controller) fn snap_resize(
    proposed: Frame,
    edges: i32,
    targets: &Targets,
    distance: f32,
) -> (Frame, Vec<Guide>) {
    let (mut left, mut top) = (proposed.x, proposed.y);
    let (mut right, mut bottom) = (
        proposed.x + proposed.width as i32,
        proposed.y + proposed.height as i32,
    );
    // Never past the opposite edge: a box keeps at least one pixel.
    if edges & LEFT != 0
        && let Some(shift) = closest(&[left], &targets.vertical, distance)
    {
        left = (left + shift).min(right - 1);
    }
    if edges & RIGHT != 0
        && let Some(shift) = closest(&[right], &targets.vertical, distance)
    {
        right = (right + shift).max(left + 1);
    }
    if edges & TOP != 0
        && let Some(shift) = closest(&[top], &targets.horizontal, distance)
    {
        top = (top + shift).min(bottom - 1);
    }
    if edges & BOTTOM != 0
        && let Some(shift) = closest(&[bottom], &targets.horizontal, distance)
    {
        bottom = (bottom + shift).max(top + 1);
    }
    let snapped = Frame {
        x: left,
        y: top,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
        rotation: 0,
    };
    let moved_xs: Vec<i32> = [(LEFT, left), (RIGHT, right)]
        .into_iter()
        .filter(|(edge, _)| edges & edge != 0)
        .map(|(_, at)| at)
        .collect();
    let moved_ys: Vec<i32> = [(TOP, top), (BOTTOM, bottom)]
        .into_iter()
        .filter(|(edge, _)| edges & edge != 0)
        .map(|(_, at)| at)
        .collect();
    let mut guides = guides_for(&moved_xs, &targets.vertical, (top, bottom), true);
    guides.extend(guides_for(
        &moved_ys,
        &targets.horizontal,
        (left, right),
        false,
    ));
    (snapped, guides)
}

/// The box around `frames`.
pub(in crate::controller) fn bounding(frames: impl IntoIterator<Item = Frame>) -> Option<Frame> {
    let mut frames = frames.into_iter();
    let first = frames.next()?;
    let (mut left, mut top) = (first.x, first.y);
    let (mut right, mut bottom) = (first.x + first.width as i32, first.y + first.height as i32);
    for frame in frames {
        left = left.min(frame.x);
        top = top.min(frame.y);
        right = right.max(frame.x + frame.width as i32);
        bottom = bottom.max(frame.y + frame.height as i32);
    }
    Some(Frame {
        x: left,
        y: top,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
        rotation: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: i32, y: i32, width: u32, height: u32) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
            rotation: 0,
        }
    }

    #[test]
    fn edges_snap_to_the_slide_edges() {
        let targets = Targets::new(1920, 1080, []);
        let ((dx, dy), guides) = snap_move(frame(4, 1000, 200, 75), &targets, 6.0);
        assert_eq!((dx, dy), (-4, 5), "left to 0, bottom to 1080");
        assert!(guides.contains(&Guide {
            vertical: true,
            at: 0,
            from: 0,
            to: 1080
        }));
        assert!(
            guides
                .iter()
                .any(|guide| !guide.vertical && guide.at == 1080)
        );
    }

    #[test]
    fn centers_snap_to_the_slide_center() {
        let targets = Targets::new(1920, 1080, []);
        // Center at 958 (858 + 200 / 2): 2 to the left of the slide's 960.
        let ((dx, dy), guides) = snap_move(frame(858, 300, 200, 100), &targets, 6.0);
        assert_eq!((dx, dy), (2, 0));
        assert_eq!(guides.len(), 1, "only the vertical center line");
        assert_eq!(guides[0].at, 960);
    }

    #[test]
    fn far_away_nothing_snaps() {
        let targets = Targets::new(1920, 1080, []);
        let ((dx, dy), guides) = snap_move(frame(300, 300, 200, 100), &targets, 6.0);
        assert_eq!((dx, dy), (0, 0));
        assert!(guides.is_empty());
    }

    #[test]
    fn another_elements_edges_and_center_are_targets() {
        let other = frame(1000, 100, 400, 200);
        let targets = Targets::new(1920, 1080, [other]);
        // Left edge 3 from the other's right edge (1400).
        let ((dx, _), guides) = snap_move(frame(1403, 500, 100, 100), &targets, 6.0);
        assert_eq!(dx, -3);
        let guide = guides.iter().find(|guide| guide.vertical).expect("a guide");
        assert_eq!(guide.at, 1400);
        assert_eq!((guide.from, guide.to), (100, 600), "spans both elements");
        // Center to the other's center (1200).
        let ((dx, _), _) = snap_move(frame(1146, 500, 100, 100), &targets, 6.0);
        assert_eq!(dx, 4);
    }

    #[test]
    fn the_closest_target_wins() {
        let targets = Targets::new(1920, 1080, [frame(3, 500, 50, 50)]);
        // Left edge at 2: the other element's edge (3) is closer than 0.
        let ((dx, _), _) = snap_move(frame(2, 200, 100, 100), &targets, 6.0);
        assert_eq!(dx, 1);
    }

    #[test]
    fn resizing_snaps_only_the_moved_edges() {
        let targets = Targets::new(1920, 1080, []);
        // Dragging the right edge to 1916: it snaps to 1920; the left stays.
        let (snapped, guides) = snap_resize(frame(100, 100, 1816, 200), RIGHT, &targets, 6.0);
        assert_eq!(snapped, frame(100, 100, 1820, 200));
        assert_eq!(guides.len(), 1);
        // The left edge is 2 from 0 but isn't being dragged: no snap.
        let (snapped, _) = snap_resize(frame(2, 100, 500, 200), BOTTOM, &targets, 6.0);
        assert_eq!(snapped, frame(2, 100, 500, 200));
        // Top-left handle: both its edges snap.
        let (snapped, _) = snap_resize(frame(3, 4, 500, 500), LEFT | TOP, &targets, 6.0);
        assert_eq!(snapped, frame(0, 0, 503, 504));
    }

    #[test]
    fn the_box_around_several_frames() {
        assert_eq!(
            bounding([frame(10, 20, 30, 40), frame(100, 5, 10, 10)]),
            Some(frame(10, 5, 100, 55))
        );
        assert_eq!(bounding([]), None);
    }
}
