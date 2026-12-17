//! Snapping while moving and resizing elements (ADR-0006).
//!
//! As in Keynote and PowerPoint: an element's edges and center snap to the
//! slide's edges and center lines and to other elements' edges and centers,
//! once within a few screen pixels, and guide lines show what it snapped
//! to. Everything here is in slide pixels and has no UI: the editor turns
//! the screen distance into slide pixels and draws the guides.

use model::Frame;

/// How close (in screen pixels) an edge or center has to come to snap.
pub(crate) const SNAP_DISTANCE: f32 = 6.0;

/// A line something can snap to: where it is across one axis, and how far
/// it reaches along the other (for its guide).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    /// Where the line is (x for a vertical line, y for a horizontal one).
    pub at: i32,
    /// Where it starts and ends along the other axis.
    pub from: i32,
    pub to: i32,
}

/// A guide to show: a line at `at`, from `from` to `to` along the other
/// axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Guide {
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
pub(crate) struct Targets {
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
            targets.add(frame);
        }
        targets
    }

    /// Adds `frame`'s edges and center.
    pub fn add(&mut self, frame: Frame) {
        let (left, top) = (frame.x, frame.y);
        let (right, bottom) = (left + frame.width as i32, top + frame.height as i32);
        for at in [left, left + frame.width as i32 / 2, right] {
            self.vertical.push(Target {
                at,
                from: top,
                to: bottom,
            });
        }
        for at in [top, top + frame.height as i32 / 2, bottom] {
            self.horizontal.push(Target {
                at,
                from: left,
                to: right,
            });
        }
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
pub(crate) fn snap_move(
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
pub(crate) fn snap_resize(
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
pub(crate) fn bounding(frames: impl IntoIterator<Item = Frame>) -> Option<Frame> {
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
#[path = "../../../tests/unit/controller/editor/snapping.rs"]
mod tests;
