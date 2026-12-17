use crate::controller::editor::snapping::{
    BOTTOM, Guide, LEFT, RIGHT, TOP, Targets, bounding, snap_move, snap_resize,
};
use model::Frame;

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
